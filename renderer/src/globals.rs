//! Per-frame values every pass reads: bind group 0.

use crate::camera::{Camera, projection};
use bytemuck::{Pod, Zeroable};

/// Must match the shaders' `Globals`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuGlobals {
	view: [[f32; 4]; 4],
	proj: [[f32; 4]; 4],
}

/// The per-frame uniform buffer, and the bind group that holds it.
pub struct Globals {
	buffer: wgpu::Buffer,
	layout: wgpu::BindGroupLayout,
	bind_group: wgpu::BindGroup,
}

impl Globals {
	pub fn new(device: &wgpu::Device) -> Self {
		let buffer = device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("globals"),
			size: size_of::<GpuGlobals>() as wgpu::BufferAddress,
			usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
			mapped_at_creation: false,
		});

		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("globals"),
			entries: &[wgpu::BindGroupLayoutEntry {
				binding: 0,
				visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
				ty: wgpu::BindingType::Buffer {
					ty: wgpu::BufferBindingType::Uniform,
					has_dynamic_offset: false,
					min_binding_size: None,
				},
				count: None,
			}],
		});

		let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("globals"),
			layout: &layout,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
		});

		Globals { buffer, layout, bind_group }
	}

	/// The layout of bind group 0, for building pipelines.
	pub fn layout(&self) -> &wgpu::BindGroupLayout {
		&self.layout
	}

	pub fn bind_group(&self) -> &wgpu::BindGroup {
		&self.bind_group
	}

	/// Writes the values for a frame seen from `camera`, for a target with the
	/// given aspect ratio.
	pub fn write(&self, queue: &wgpu::Queue, camera: &Camera, aspect: f32) {
		let globals = GpuGlobals {
			view: camera.view().to_cols_array_2d(),
			proj: projection(aspect).to_cols_array_2d(),
		};
		queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&globals));
	}
}
