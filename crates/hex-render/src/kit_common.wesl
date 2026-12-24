// `hex_render::kit_common`: shared by assets/shaders/kit_material.wesl (forward) and kit_prepass.wesl
// (depth/normal prepass), so both passes produce the same tiled world-space normal
// (crates/hex-render/src/kit_material.rs). Embedded with `load_shader_library!` rather than loaded
// as an asset: Bevy probes every asset-path WESL import as both a module and an item file
// (`shaders.wesl`, `shaders/kit_common/<item>.wesl`), which 404s on the web; a package import is
// resolved from registered shaders only.
import bevy_pbr::render::pbr_bindings;
import hex_render::wind;

struct KitParams {
    tile_inv_m: f32,
    flags: u32,
    snow: f32,
    wetness: f32,
    night: f32,
    water_time: f32,
    wash_amp: f32,
    wind_amp: f32,
    // Review-only drying-trail offset (`--water_look trail=`, water.rs `WaterLook`): the soaked
    // sheen darkens to x(0.8 - this), 0 in every shipped build.
    trail_delta: f32,
    // Linear leaf - flower colour of a FLAG_BLOSSOM slot (A 1): out of season a texel shifts by
    // its blossom coverage times this.
    blossom: vec4<f32>,
    // A FLAG_ANIMAL slot's rig (hex_render::animal): (hipY, front hip z, back hip z, swing rad) and
    // (neck pivot y, neck pivot z, head rad, bob rad). 0 on other slots.
    animal_rig: vec4<f32>,
    animal_head: vec4<f32>,
}

const FLAG_TILEABLE: u32 = 1u;
const FLAG_MASKS: u32 = 2u;
// A foliage slot: takes the per-instance seasonal tint (hex_render::hooks, crates/hex-render/src/hooks.rs).
const FLAG_FOLIAGE: u32 = 4u;
// Coast-bed sand: the live swash wet band (kit_material.wesl), on the water's clock in `water_time`.
const FLAG_WET_BAND: u32 = 8u;
// Sways in the wind (hex_render::foliage_wind, in the vertex stage of every pass) with amplitude
// `wind_amp`: a tree leans from its base by height and flexes by TEXCOORD_1 U, a plant bends by U².
const FLAG_WIND_TREE: u32 = 16u;
const FLAG_WIND_PLANT: u32 = 32u;
const FLAG_WET_SEABED: u32 = 64u;
// Seasonal blossom: the unique ORM's A is 1 - blossom coverage; a season index that hides blossom
// shifts it to leaf by `blossom` (kit_material.wesl, hooks.wesl `blossom_shown`).
const FLAG_BLOSSOM: u32 = 128u;
// A farm animal: walks and grazes by its MeshTag motion word (hex_render::animal_motion, in the
// vertex stage of every pass). Never a foliage slot, so the tag is not a season index there.
const FLAG_ANIMAL: u32 = 256u;
// The wet band's drying trail (kit_material.wesl), set by water::tick on every tier but Low.
const FLAG_WET_TRAIL: u32 = 512u;
// A coalesced slot group (hex-play play::coalesce): COLOR_0 RGB is the vertex's slot colour.
const FLAG_SLOT_COLORS: u32 = 1024u;
// With FLAG_SLOT_COLORS on opaque slots: COLOR_0 A is the vertex's slot roughness.
const FLAG_VERTEX_ROUGHNESS: u32 = 2048u;
// An evergreen foliage slot (conifer needles, hex_render::hooks::is_evergreen): green through spring
// and autumn, and in winter it carries a light snow dusting over its green (kit_material.wesl,
// with FLAG_FOLIAGE).
const FLAG_EVERGREEN: u32 = 4096u;
// A tunnel bore's interior slot (hex_render::kit_material `is_sheltered`): no live weather surface.
const FLAG_SHELTERED: u32 = 8192u;
// A wildflower's foliage slot (hex_render::hooks::is_wildflower, the station's flower boxes too):
// the lying snow dulls its petals and covers it whatever way its cards face (kit_material.wesl,
// owner SQ8 O2, SQ4 O1).
const FLAG_WILDFLOWER: u32 = 16384u;
// A grass or crop foliage slot (hex_render::hooks::is_straw: wheat, marram, reeds): its autumn
// straw index tints the texel after it moves 0.75 of the way to its luminance (kit_material.wesl,
// owner SQ3 O1).
const FLAG_STRAW: u32 = 32768u;
// A tileable set projected straight down (`TileSet::planar`): see `tile_frame`.
const FLAG_PLANAR: u32 = 65536u;

// Whether COLOR_0 is a coalesced group's slot colour rather than the mouth fan's detail weight.
fn slot_colors() -> bool {
    return (kit.flags & FLAG_SLOT_COLORS) != 0u;
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> kit: KitParams;
// The season's and weather's wind (hex_render::wind `KIT_WIND`, one buffer every kit material
// shares), read by the foliage sway in the vertex stage of every pass.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<storage, read> kit_wind: wind::WindParams;

fn tileable() -> bool {
    return (kit.flags & FLAG_TILEABLE) != 0u;
}

// The normal transform `transpose(inverse(m))`, via the adjugate (WGSL has no `inverse`):
// for column-major columns a, b, c, the inverse's ROWS are cross(b,c), cross(c,a), cross(a,b),
// all over det = dot(a, cross(b,c)); packed as columns they are already transpose(inverse(m)).
// Transposing again yields inverse(m), which mirrors a yawed piece's normals about Y.
fn kit_normal_basis(m: mat3x3<f32>) -> mat3x3<f32> {
    let a = m[0];
    let b = m[1];
    let c = m[2];
    let r0 = cross(b, c);
    let det = dot(a, r0);
    return mat3x3(r0 / det, cross(c, a) / det, cross(a, b) / det);
}

// World-space tiling frame. A tileable set is bound in StandardMaterial's base_color / normal_map /
// metallic_roughness slots and sampled at `uv`. Texture "up" is -Z on up-facing surfaces (the
// Blender bake plane's +Y) and +Y on walls. Image rows run top-down, so v is negated. T, B, N match
// Blender's tangent space for the bake plane, so the OpenGL-convention normal map applies directly.
// Constraints: AO comes from masks.A, never the tile ORM's R; there is no back-face normal flip
// (tileable slots must be single-sided and opaque, enforced by `slot_requests`); the basis switches
// hard at |N.y| = 0.5, so slopes near 60 degrees show a UV/normal seam. The planned caps and sides
// avoid all three. `uv` turns with N about the world origin, so on curved ground a directional set
// bends into rings, more the farther from the origin; a FLAG_PLANAR set (the desert's sand ripples)
// takes plain world x and z instead, the same on level ground.
struct TileFrame {
    T: vec3<f32>,
    B: vec3<f32>,
    N: vec3<f32>,
    uv: vec2<f32>,
}

fn tile_frame(world_normal: vec3<f32>, world_position: vec3<f32>) -> TileFrame {
    let N = normalize(world_normal);
    var up = vec3(0.0, 1.0, 0.0);
    if (abs(N.y) >= 0.5) {
        up = vec3(0.0, 0.0, -1.0);
    }
    let B = normalize(up - N * dot(N, up));
    let T = cross(B, N);
    let turned = vec2(dot(world_position, T), -dot(world_position, B));
    let uv = select(turned, world_position.xz, (kit.flags & FLAG_PLANAR) != 0u);
    return TileFrame(T, B, N, uv * kit.tile_inv_m);
}

// The tile normal map applied in the frame. Call only under `tileable()` (uniform control flow).
fn tiled_normal(f: TileFrame) -> vec3<f32> {
    let tn = textureSample(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, f.uv).xyz * 2.0 - 1.0;
    return normalize(f.T * tn.x + f.B * tn.y + f.N * tn.z);
}

// A tiled normal `n` faded to the frame's geometric normal by the COLOR_0 detail weight `detail`
// (the river mouth fan, kit_material.wesl): at 0 the slot has no normal relief, in colour or in the
// normal prepass SSAO reads.
fn detail_normal(f: TileFrame, n: vec3<f32>, detail: f32) -> vec3<f32> {
    return normalize(mix(f.N, n, detail));
}
