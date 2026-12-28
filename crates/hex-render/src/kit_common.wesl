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
    // (neck pivot y, neck pivot z, head rad, bob rad). A FLAG_PERSON slot's legs and arms
    // (hex_render::person). 0 on other slots.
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
// A townsperson: walks by its MeshTag person word (hex_render::person_motion, in the vertex stage of every
// pass), and that word picks its clothes' colours (kit_material.wesl). Never a foliage or an animal slot.
const FLAG_PERSON: u32 = 4194304u;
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
// A tileable set coloured by `mottle` and swelled by `swell` (`TileSet::mottle`, the tundra's moss; the set
// must be `planar` too, `swell` reads the world position from its UV).
const FLAG_MOTTLE: u32 = 131072u;
// Old snow lying all year (`Slot::old_snow`): kit_material.wesl turns it back into its set's ground as
// lying snow covers the world.
const FLAG_OLD_SNOW: u32 = 262144u;
// The swamp's peat with the shader's moss over it (`TileSet::bog`; the set must be `planar` too): see `bog`.
const FLAG_BOG: u32 = 524288u;
// The dark grass outside the swamp's peat (`Slot::bog_rim`): see `bog_spill`.
const FLAG_BOG_RIM: u32 = 1048576u;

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
// avoid all three. Up-facing ground takes plain world x and z for `uv`: a `uv` turned with N about the
// world origin smears on curved ground, more the farther from the origin (gravel river banks 144 m out).
// Walls keep the turned `uv`; a FLAG_PLANAR set takes world x and z there too.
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
    let uv = select(turned, world_position.xz, abs(N.y) >= 0.5 || (kit.flags & FLAG_PLANAR) != 0u);
    return TileFrame(T, B, N, uv * kit.tile_inv_m);
}

// The set's own normal map in the frame.
fn set_normal(f: TileFrame) -> vec3<f32> {
    let tn = textureSample(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, f.uv).xyz * 2.0 - 1.0;
    return normalize(f.T * tn.x + f.B * tn.y + f.N * tn.z);
}

// The tile normal map applied in the frame, with the ground's low swells. Call only under `tileable()` (uniform control flow).
fn tiled_normal(f: TileFrame) -> vec3<f32> {
    let n = set_normal(f);
    if ((kit.flags & FLAG_BOG) != 0u) {
        return bog_normal(n, bog_field(f.uv / kit.tile_inv_m));
    }
    if ((kit.flags & FLAG_MOTTLE) == 0u) {
        return n;
    }
    let slope = swell(f.uv / kit.tile_inv_m);
    return normalize(n - vec3(slope.x, 0.0, slope.y));
}

// A tiled normal `n` faded to the frame's geometric normal by the COLOR_0 detail weight `detail`
// (the river mouth fan, kit_material.wesl): at 0 the slot has no normal relief, in colour or in the
// normal prepass SSAO reads.
fn detail_normal(f: TileFrame, n: vec3<f32>, detail: f32) -> vec3<f32> {
    return normalize(mix(f.N, n, detail));
}

// The tundra moss's large patches (FLAG_MOTTLE), on a texel `albedo` of its set at world (x, z) `p`: browner
// and greener stretches some 8 m across, rusty and pale patches of a metre or two with ragged edges, and the
// set's lichen gathered in the pale ones. World-space, so it runs on across tiles and their overlays; each
// octave is turned off the lattice's axes, or its cells read as squares. Hash noise with no texture and no
// derivative, so it needs no uniform control flow.
fn mottle(albedo: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    let a = vec2(0.86 * p.x + 0.51 * p.y, 0.86 * p.y - 0.51 * p.x);
    let b = vec2(0.45 * p.x - 0.89 * p.y, 0.45 * p.y + 0.89 * p.x);
    let hue = wind::value_noise(a / 8.3, 0x61c1u) + 0.5 * wind::value_noise(b / 3.1, 0x2f07u) - 0.75;
    let rag = 0.6 * wind::value_noise(p / 0.47, 0x7a35u) + 0.4 * wind::value_noise(a / 0.13, 0x18d3u) - 0.5;
    let rust = smoothstep(0.80, 0.94, wind::value_noise(b / 1.9, 0x135bu) + 0.50 * rag);
    let pale = smoothstep(0.54, 0.92, wind::value_noise(a / 1.6, 0x4e29u) + 0.60 * rag) * (1.0 - rust);
    // The set's lichen is its only texel with much blue: outside the pale patches most of it goes.
    let lichen = smoothstep(0.10, 0.28, albedo.b);
    let moss = mix(albedo, vec3(0.115, 0.095, 0.026), lichen * (1.0 - pale) * 0.85);
    let stretch = 1.0 + hue * vec3(0.34, 0.06, 0.0);
    return moss * stretch * (1.0 + rust * vec3(0.35, -0.30, -0.35)) * (1.0 + pale * vec3(0.36, 0.44, 0.72));
}

// Low swells of the moss (FLAG_MOTTLE) as a slope at world (x, z) `p`. The level band inside every tundra
// border has no relief of its own, which under snow would draw the hexagons as smooth strips.
fn swell(p: vec2<f32>) -> vec2<f32> {
    let q = vec2(0.77 * p.x + 0.64 * p.y, 0.77 * p.y - 0.64 * p.x) / 3.4;
    // The approved look took differences 0.2 ahead of `q`: the exact slope 0.07 ahead is closest to it (mean 0.4 degrees).
    let g = 0.36 / 3.4 * wind::value_noise_slope(q + 0.07, 0x3c77u);
    return vec2(0.77 * g.x - 0.64 * g.y, 0.64 * g.x + 0.77 * g.y);
}

// How deep the snow of a FLAG_OLD_SNOW sheet lies at world (x, z) `p`, about 0.5 where it melts out: `cover` runs
// from 1 at the sheet's middle to 0 at its rim, and the noise bends the line between, so every patch melts to an
// outline of its own.
fn old_snow(cover: f32, p: vec2<f32>) -> f32 {
    let q = vec2(0.6 * p.x - 0.8 * p.y, 0.6 * p.y + 0.8 * p.x);
    let wave = 1.15 * (wind::value_noise(q / 1.5, 0x5a11u) - 0.5) + 0.75 * (wind::value_noise(p / 0.7, 0x0b93u) - 0.5);
    let crumb = 0.12 * (wind::value_noise(q / 0.07, 0x6e2fu) - 0.5);
    // The noise dies out at the rim, so the sheet's own edge never cuts the snow, and eases at the middle,
    // so a patch seldom melts into a ring.
    return cover + (wave + crumb) * smoothstep(0.0, 0.35, cover) * (1.0 - 0.45 * cover);
}

// `wind::value_noise` (x) with its slope over `p` (yz), from the same four lattice values.
fn noise_slope(p: vec2<f32>, seed: u32) -> vec3<f32> {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let i = vec2<i32>(c);
    let a = wind::lattice(i, seed);
    let b = wind::lattice(i + vec2(1, 0), seed);
    let d = wind::lattice(i + vec2(0, 1), seed);
    let e = wind::lattice(i + vec2(1, 1), seed);
    let k = a - b - d + e;
    return vec3(a + (b - a) * u.x + (d - a) * u.y + k * u.x * u.y, du.x * (b - a + k * u.y), du.y * (d - a + k * u.x));
}

// The swamp ground's two world-space noises (FLAG_BOG) at world (x, z) `p`: the moss's large patches, its small
// ones, and the slope of the low swells both make. They run on across tiles and overlays. The slopes come with
// the values, so a pixel costs two noise samples in each pass (`bog_line` takes two more near a tile's border, in the
// main pass). hex_play's `grass::moss_at` is the CPU twin.
struct BogField {
    large: f32,
    small: f32,
    slope: vec2<f32>,
}

fn bog_field(p: vec2<f32>) -> BogField {
    let a = noise_slope(vec2(0.77 * p.x + 0.64 * p.y, 0.77 * p.y - 0.64 * p.x) / 3.1, 0x3c77u);
    let b = noise_slope(vec2(0.45 * p.x - 0.89 * p.y, 0.45 * p.y + 0.89 * p.x) / 1.3, 0x2f07u);
    let sa = 0.105 * a.yz;
    let sb = 0.055 * b.yz;
    let slope = vec2(0.77 * sa.x - 0.64 * sa.y + 0.45 * sb.x + 0.89 * sb.y, 0.64 * sa.x + 0.77 * sa.y - 0.89 * sb.x + 0.45 * sb.y);
    return BogField(a.x, b.x, slope);
}

fn bog_normal(n: vec3<f32>, field: BogField) -> vec3<f32> {
    return normalize(n - vec3(field.slope.x, 0.0, field.slope.y));
}

// The linear colour where the grass and peat sets meet (`_swamp_ground.py` RIM_DARK), and the grass set's mean
// roughness there: at COLOR_0 A = 0 the peat shows both, so neither colour nor gloss marks the line.
const BOG_RIM: vec3<f32> = vec3(0.088, 0.182, 0.028);
const BOG_RIM_ROUGH: f32 = 0.86;
// The bare mud of a pool's bed and margin.
const BOG_MUD: vec3<f32> = vec3(0.030, 0.022, 0.014);
// The tall grass just outside the moss, in patches: its shaded depth and its blades.
const BOG_TALL_DEEP: vec3<f32> = vec3(0.012, 0.028, 0.006);
const BOG_TALL: vec3<f32> = vec3(0.046, 0.094, 0.016);
// The moss from the bottom of its tufts to their tips.
const MOSS_DEEP: vec3<f32> = vec3(0.020, 0.030, 0.006);
const MOSS_TIP: vec3<f32> = vec3(0.105, 0.130, 0.028);

struct BogGround {
    color: vec3<f32>,
    rough: f32,
    // The share of the ground under the damp film (kit_material.wesl), and of the peat's hollows, where rain stands.
    peat: f32,
    hollow: f32,
}

// The swamp's edge, drawn apart from the line where the grass and peat sets meet, which keeps the tile's six sides.
// That line's plain distance (m) from the tile's middle, the widths (m) of the dark grass outside it and of the way in
// to the open peat inside it (`_swamp_ground.py` RIM, BAND, FADE), and the world grid of tile centres
// (`Axial::to_world`), all checked by kit_material.rs.
const BOG_CHANGE: f32 = 12.6064;
const BOG_BAND: f32 = 0.45;
const BOG_FADE: f32 = 1.45;
const BOG_GRID: vec2<f32> = vec2(27.7128, 48.0);
// Half the width (m) over which the moss thins out into the grass.
const BOG_FEATHER: f32 = 0.25;
// The moss there, before its tufts.
const BOG_EDGE_MOSS: vec3<f32> = vec3(0.062, 0.098, 0.018);

// The inverse of smoothstep's curve: COLOR_0 A back to the plain way across its band.
fn unsmooth(a: f32) -> f32 {
    return 0.5 - sin(asin(clamp(1.0 - 2.0 * a, -1.0, 1.0)) / 3.0);
}

// How far (m) inside the line where the sets meet the moss starts at world (x, z) `p`, negative outside it: a rough
// round shape about the tile's middle, cut back at the corners, with bays metres long and an edge frayed over
// a hand or two. Only for ground near a tile's border: it has no direction at the middle.
fn bog_line(field: BogField, p: vec2<f32>) -> f32 {
    let even = p - BOG_GRID * round(p / BOG_GRID);
    let odd = p - BOG_GRID * (round(p / BOG_GRID - 0.5) + 0.5);
    let at = abs(select(odd, even, dot(even, even) < dot(odd, odd)));
    let facing = max(at.x, 0.5 * at.x + 0.8660254 * at.y) / length(at);
    let bay = wind::value_noise(vec2(0.92 * p.x + 0.39 * p.y, 0.92 * p.y - 0.39 * p.x) / 4.3, 0x4d1bu) - 0.5;
    let rag = wind::value_noise(vec2(0.6 * p.x - 0.8 * p.y, 0.6 * p.y + 0.8 * p.x) / 0.42, 0x33a9u) - 0.5;
    let reach = 12.6 + 4.0 * bay + (field.large - 0.5) + 1.3 * (field.small - 0.5);
    return clamp(BOG_CHANGE - reach * facing, -0.28, 1.25) + 0.75 * rag;
}

fn bog_edge_moss(field: BogField) -> vec3<f32> {
    return BOG_EDGE_MOSS * (1.0 + (field.small - 0.5) * vec3(0.7, 0.15, -0.1));
}

// The share of moss over the dark grass outside the peat (FLAG_BOG_RIM) at world (x, z) `p`, by its COLOR_0 A `detail`
// (`_swamp_ground.py` `rim_color`: 1 on plain grass, 0 where the sets meet, where it equals `bog`'s). None is left where
// the grass is plain, so none reaches the tile's border.
fn bog_spill(field: BogField, detail: f32, p: vec2<f32>) -> f32 {
    let past = BOG_BAND * (unsmooth(1.0 - detail) - 1.0);
    let line = bog_line(field, p);
    return smoothstep(line - BOG_FEATHER, line + BOG_FEATHER, past) * smoothstep(-0.44, -0.2, past);
}

// The swamp ground: the peat set's `albedo` and `orm` (G its roughness, R and B the moss's clumps and tufts,
// `mat_peat.py`) under moss, by `field` and COLOR_0 `ground` (`_swamp_ground.py` `ground_color`: R the moss bias,
// 0.5 for none; G the bare wet pool bed, which is smooth mud so no grain breaks a waterline; A the way in from
// the grass rim, over which the grass thins out at `bog_line` of world (x, z) `p`). The peat grades into the moss: a narrow
// step by the clumps would break into hard dark flecks far away.
fn bog(albedo: vec3<f32>, orm: vec3<f32>, field: BogField, ground: vec4<f32>, p: vec2<f32>) -> BogGround {
    let lie = 0.62 * field.large + 0.38 * field.small + 1.1 * (ground.r - 0.5);
    let clump = orm.r - 0.5;
    let tuft = orm.b - 0.5;
    let moss = smoothstep(0.38, 0.64, lie + 0.17 * clump + 0.14 * tuft) * (1.0 - ground.g);
    let green = mix(MOSS_DEEP, MOSS_TIP, orm.b) * (1.0 + (field.small - 0.5) * vec3(0.7, 0.15, -0.1));
    let peat = mix(vec3(1.45, 1.55, 1.30) * albedo, BOG_MUD, 0.9 * ground.g);
    var color = mix(peat, green, moss);
    // Thin moss is already dull, and the film leaves only thick moss: gloss that followed the moss's edge would glint.
    var rough = mix(mix(orm.g, 0.40, ground.g), 0.94, smoothstep(0.0, 0.45, moss));
    var film = 1.0 - smoothstep(0.5, 1.0, moss);
    var hollow = (1.0 - moss) * (1.0 - smoothstep(0.31, 0.36, lie + 0.42 * clump));
    if (ground.a < 1.0) {
        let way = unsmooth(ground.a);
        let past = BOG_FADE * way;
        // The set's own grain, none where the sets meet.
        let own = smoothstep(0.0, 0.25, way);
        let line = bog_line(field, p) - own * (0.40 * clump + 0.17 * tuft);
        let inner = smoothstep(0.90, 1.0, way);
        let open = max(smoothstep(line - BOG_FEATHER, line + BOG_FEATHER, past), inner);
        let deep = max(smoothstep(line, line + 0.8, past), inner) * own;
        let patches = own * smoothstep(line - 0.7, line + 0.15, past) * smoothstep(0.32, 0.68, 0.5 * field.small + 0.5 * orm.r);
        let grass = mix(BOG_RIM * (1.0 + 0.7 * tuft * own), mix(BOG_TALL_DEEP, BOG_TALL, orm.b), 0.6 * patches);
        color = mix(grass, mix(bog_edge_moss(field) * (1.0 + 0.9 * tuft * own), color, deep), open);
        rough = mix(mix(BOG_RIM_ROUGH, 0.94, open), rough, open * deep);
        film *= open * deep;
        hollow *= open * deep;
    }
    return BogGround(color, rough, film, hollow);
}
