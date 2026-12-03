// Draws a level's walls and flats, untextured, lit with Doom's light
// diminishing. Each subsector's floor and ceiling is tinted its own colour.

struct Globals {
	view: mat4x4<f32>,
	proj: mat4x4<f32>,
}

struct Sector {
	floor: f32,
	ceiling: f32,
	light: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<storage, read> sectors: array<Sector>;

// Must match `level_mesh::Height`
const HEIGHT_FLOOR: u32 = 0u;
const HEIGHT_CEILING: u32 = 1u;
const HEIGHT_UPPER_BOTTOM: u32 = 2u;

// Must match `level_mesh::NO_SUBSECTOR`
const NO_SUBSECTOR: u32 = 0xffffffffu;

struct VertexInput {
	@location(0) pos: vec2<f32>,
	@location(1) sector: u32,
	@location(2) other: u32,
	@location(3) height: u32,
	@location(4) contrast: f32,
	@location(5) subsector: u32,
}

struct VertexOutput {
	@builtin(position) clip: vec4<f32>,
	// View-space depth, in map units
	@location(0) depth: f32,
	// Light level, 0–15
	@location(1) @interpolate(flat) light: f32,
	@location(2) @interpolate(flat) subsector: u32,
}

fn height_of(v: VertexInput) -> f32 {
	let sector = sectors[v.sector];
	switch v.height {
		case HEIGHT_FLOOR: {
			return sector.floor;
		}
		case HEIGHT_CEILING: {
			return sector.ceiling;
		}
		case HEIGHT_UPPER_BOTTOM: {
			return min(sector.ceiling, max(sectors[v.other].ceiling, sector.floor));
		}
		default: { // HEIGHT_LOWER_TOP
			return max(sector.floor, min(sectors[v.other].floor, sector.ceiling));
		}
	}
}

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
	let view_pos = globals.view * vec4(v.pos, height_of(v), 1.0);

	var out: VertexOutput;
	out.clip = globals.proj * view_pos;
	out.depth = -view_pos.z;
	out.light = clamp(floor(sectors[v.sector].light / 16.0) + v.contrast, 0.0, 15.0);
	out.subsector = v.subsector;
	return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
	// The COLORMAP row Doom would use: 0 is full brightness, 31 nearly black
	let row = clamp(floor(4.0 * (15.0 - in.light) - 1280.0 / max(in.depth, 1.0)), 0.0, 31.0);
	var color = vec3(1.0 - row / 32.0);
	if in.subsector != NO_SUBSECTOR {
		color *= tint(in.subsector);
	}
	return vec4(color, 1.0);
}

// A pale colour picked from an index
fn tint(index: u32) -> vec3<f32> {
	var hash = index * 2654435761u;
	hash ^= hash >> 15u;
	let hue = f32(hash & 0xffffu) / 65535.0;
	let k = fract(hue + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0));
	let rgb = clamp(abs(k * 6.0 - 3.0) - 1.0, vec3(0.0), vec3(1.0));
	return mix(vec3(1.0), rgb, 0.6);
}
