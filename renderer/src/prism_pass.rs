//! Draws the outlines of axis-aligned boxes, such as mobjs' bounds in a debug
//! view.

use crate::DEPTH_FORMAT;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// The vertices in one box: both ends of its 12 edges.
const VERTICES_PER_PRISM: u32 = 24;

/// How many boxes the instance buffer holds at first.
const INITIAL_CAPACITY: usize = 256;

/// An axis-aligned rectangular prism.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prism {
	pub min: Vec3,
	pub max: Vec3,
}

/// One box's entry in the instance buffer. Must match the shader's `Instance`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuPrism {
	min: [f32; 3],
	max: [f32; 3],
}

pub struct PrismPass {
	pipeline: wgpu::RenderPipeline,
	instances: wgpu::Buffer,
	/// How many boxes `instances` has room for.
	capacity: usize,
	/// How many boxes the next `draw` draws.
	count: u32,
}

impl PrismPass {
	/// Builds the pipeline, which draws into textures of `format`. Bind group
	/// 0 must have `globals_layout`.
	pub fn new(
		device: &wgpu::Device,
		format: wgpu::TextureFormat,
		globals_layout: &wgpu::BindGroupLayout,
	) -> Self {
		let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/prisms.wgsl"));

		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
			label: Some("prisms"),
			bind_group_layouts: &[Some(globals_layout)],
			immediate_size: 0,
		});

		let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("prisms"),
			layout: Some(&pipeline_layout),
			vertex: wgpu::VertexState {
				module: &shader,
				entry_point: Some("vs_main"),
				compilation_options: Default::default(),
				buffers: &[Some(wgpu::VertexBufferLayout {
					array_stride: size_of::<GpuPrism>() as wgpu::BufferAddress,
					step_mode: wgpu::VertexStepMode::Instance,
					attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
				})],
			},
			primitive: wgpu::PrimitiveState {
				topology: wgpu::PrimitiveTopology::LineList,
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

		let instances = instance_buffer(device, INITIAL_CAPACITY);
		PrismPass { pipeline, instances, capacity: INITIAL_CAPACITY, count: 0 }
	}

	/// Replaces the boxes to draw, growing the instance buffer if needed.
	pub fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, prisms: &[Prism]) {
		if prisms.len() > self.capacity {
			self.capacity = prisms.len().next_power_of_two();
			self.instances = instance_buffer(device, self.capacity);
		}

		let prisms: Vec<GpuPrism> = (prisms.iter())
			.map(|prism| GpuPrism { min: prism.min.to_array(), max: prism.max.to_array() })
			.collect();
		if !prisms.is_empty() {
			queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&prisms));
		}
		self.count = prisms.len() as u32;
	}

	/// Draws the boxes last written. Bind group 0 must already be set.
	pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
		if self.count > 0 {
			pass.set_pipeline(&self.pipeline);
			pass.set_vertex_buffer(0, self.instances.slice(..));
			pass.draw(0..VERTICES_PER_PRISM, 0..self.count);
		}
	}
}

/// An instance buffer with room for `capacity` boxes.
fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
	device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("prisms"),
		size: (capacity * size_of::<GpuPrism>()) as wgpu::BufferAddress,
		usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
		mapped_at_creation: false,
	})
}

#[cfg(test)]
mod tests {
	#[test]
	fn shader_is_valid() {
		use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

		let source = include_str!("shaders/prisms.wgsl");
		let module = wgpu::naga::front::wgsl::parse_str(source)
			.unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
		Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module).unwrap();
	}
}
