// Draws the edges of axis-aligned boxes as lines, one instance each.

struct Globals {
	view: mat4x4<f32>,
	proj: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;

struct Instance {
	@location(0) min: vec3<f32>,
	@location(1) max: vec3<f32>,
}

// Both ends of each edge. A corner's x, y and z are the box's maximum where its
// bits 0, 1 and 2 are set.
const EDGES = array<u32, 24>(
	0u, 1u, 1u, 3u, 3u, 2u, 2u, 0u, // bottom
	4u, 5u, 5u, 7u, 7u, 6u, 6u, 4u, // top
	0u, 4u, 1u, 5u, 2u, 6u, 3u, 7u, // sides
);

const COLOR = vec3(1.0, 0.5, 0.1);

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> @builtin(position) vec4<f32> {
	let corner = EDGES[index];
	let is_max = vec3((corner & 1u) != 0u, (corner & 2u) != 0u, (corner & 4u) != 0u);
	let pos = select(instance.min, instance.max, is_max);
	return globals.proj * globals.view * vec4(pos, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
	return vec4(COLOR, 1.0);
}
