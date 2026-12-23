// `hex_render::shelter`: the dry spaces under sheltering pieces (tunnel bores, bridge decks, viaduct
// arches, the station shelter's roof), one buffer every reader shares (crates/hex-render/src/shelter.rs,
// `SHELTERS`, written by hex_play::precip). Embedded like kit_common. Declares one binding, 105 in the
// material group (`constants::MATERIAL_BIND_GROUP`; the grass pipelines define it as their group 2),
// and samples no texture.
//
// Layout: a header word (count, 0, 0, 0), then per box three words: (a.xy, b.xy) the axis ends in
// world xz, (half width, floor, ceiling on the axis, pitch: how far the ceiling falls per metre off the
// axis), and the plan bounds (min x, min z, max x, max z) padded by SHELTER_FALL, a cheap reject; 32
// box slots. Then a SHELTER_GRID x SHELTER_GRID plan grid over the union of those bounds: its header
// (origin x, origin z, cells per m in x and z), then per cell (row-major in z) the mask of the boxes
// whose padded bounds touch it, as two exact floats (its low and high 16 bits), two cells a word. A
// point outside the grid, or in an empty cell, costs one read; one near a roof tests only its boxes.
//
// `cover(p)` is how sheltered a surface point is, 0..1: 1 inside a box's footprint between its floor
// (less SHELTER_FLOOR_EPS) and its ceiling (pitched, evaluated at the footprint's edge for a point
// beside it), easing to 0 over SHELTER_FALL m outside the footprint. shelter.rs `cover` is the CPU twin.
// The receivers call it only while lying snow, wetness or rain is on, so summer runs none of it.

const SHELTER_FALL: f32 = 0.45;
const SHELTER_FLOOR_EPS: f32 = 0.5;
const SHELTER_GRID: u32 = 16u;
// The grid header's index in `boxes` (buffer word 1 + 3 * 32).
const SHELTER_GRID_AT: u32 = 96u;

struct Shelters {
    count: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    boxes: array<vec4<f32>>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<storage, read> shelters: Shelters;

fn cover(p: vec3<f32>) -> f32 {
    if (shelters.count == 0u) {
        return 0.0;
    }
    let g = shelters.boxes[SHELTER_GRID_AT];
    let cell = floor((p.xz - g.xy) * g.zw);
    if (min(cell.x, cell.y) < 0.0 || max(cell.x, cell.y) >= f32(SHELTER_GRID)) {
        return 0.0;
    }
    let k = u32(cell.y) * SHELTER_GRID + u32(cell.x);
    let w = shelters.boxes[SHELTER_GRID_AT + 1u + k / 2u];
    let half = select(w.xy, w.zw, (k & 1u) == 1u);
    var m = u32(half.x) | (u32(half.y) << 16u);
    var c = 0.0;
    while (m != 0u) {
        let i = firstTrailingBit(m);
        m &= m - 1u;
        let bounds = shelters.boxes[3u * i + 2u];
        if (p.x < bounds.x || p.z < bounds.y || p.x > bounds.z || p.z > bounds.w) {
            continue;
        }
        let lo = shelters.boxes[3u * i + 1u];
        if (p.y < lo.y - SHELTER_FLOOR_EPS || p.y > lo.z) {
            continue;
        }
        let ab = shelters.boxes[3u * i];
        let axis = ab.zw - ab.xy;
        let len = max(length(axis), 1e-4);
        let d = axis / len;
        let rel = p.xz - ab.xy;
        let along = dot(rel, d);
        let off = abs(rel.x * d.y - rel.y * d.x);
        if (p.y > lo.z - lo.w * min(off, lo.x)) {
            continue;
        }
        let out = vec2(max(max(-along, along - len), 0.0), max(off - lo.x, 0.0));
        c = max(c, 1.0 - smoothstep(0.0, SHELTER_FALL, length(out)));
    }
    return c;
}
