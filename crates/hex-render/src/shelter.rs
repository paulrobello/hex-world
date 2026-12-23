//! The shelter mask (P5, owner PSQ1 O1): the dry spaces under the sheltering pieces (tunnel bores,
//! bridge decks, viaduct arches, the station shelter's roof) in one storage buffer, [`SHELTERS`],
//! that the falling particles (`hex_play::precip`), the kit's lying snow and wetness, the grass and
//! the water's rain rings and ice snow all read (`shelter.wesl`, binding 105). `hex_play::precip`
//! writes it from the placed boxes; it holds no box until then, so every reader sees open sky.
//!
//! [`cover`] is `shelter.wesl` `cover`'s CPU twin over the same words.
use bevy::{prelude::*, render::storage::ShaderBuffer};

/// The shared shelter buffer (binding 105): a header word, [`WORDS_PER_BOX`] words per box for
/// [`MAX_SHELTERS`] boxes, then the [`GRID`] (its header and one box mask per cell), always [`WORDS`]
/// long so a rewrite reuses the GPU buffer.
pub const SHELTERS: Handle<ShaderBuffer> =
    bevy::asset::uuid_handle!("33aca03d-aa25-41ad-a65d-c8ce42862590");

/// The most boxes the buffer holds (the ones nearest the camera, `hex_play::precip`).
pub const MAX_SHELTERS: usize = 32;
/// Words (`vec4<f32>`) per box: the axis, (half, floor, ceiling, pitch) and the padded plan bounds.
pub const WORDS_PER_BOX: usize = 3;
/// Cells per side of the plan grid over the boxes' padded bounds: each cell holds the mask of the
/// boxes whose padded bounds touch it, so a point away from every box reads one cell and stops, and
/// one near a roof tests only that roof's boxes.
pub const GRID: usize = 16;
/// Where the grid starts: its header `(origin x, origin z, cells per m in x, cells per m in z)`, then
/// per cell (row-major in z) its 32-bit box mask as two exact floats, the low and the high 16 bits.
pub const GRID_AT: usize = 1 + WORDS_PER_BOX * MAX_SHELTERS;
/// The buffer's length in words (`vec4<f32>`).
pub const WORDS: usize = GRID_AT + 1 + GRID * GRID / 2;
/// How far outside a box's footprint (m) the cover eases to 0: the soft edge.
pub const FALL: f32 = 0.45;
/// How far under a box's floor (m) a surface still counts as inside it: the ground under a box whose
/// floor is the tile's level (the station shelter) sits at or a little under it.
pub const FLOOR_EPS: f32 = 0.5;

/// One box as the buffer holds it: axis ends `a`, `b` (world xz), `half` width either side, `floor`,
/// `ceiling` on the axis and `pitch` (m of ceiling fall per m off the axis).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShelterBox {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
    pub floor: f32,
    pub ceiling: f32,
    pub pitch: f32,
}

/// The buffer's words for `boxes` (at most [`MAX_SHELTERS`] taken): the header `(count, 0, 0, 0)`
/// with the count's bits in x, then per box `(a, b)`, `(half, floor, ceiling, pitch)` and its plan
/// bounds padded by [`FALL`] (unused slots zero), then the [`GRID`] over the union of those bounds.
pub fn words(boxes: &[ShelterBox]) -> Vec<[f32; 4]> {
    let n = boxes.len().min(MAX_SHELTERS);
    let mut out = Vec::with_capacity(WORDS);
    out.push([f32::from_bits(n as u32), 0.0, 0.0, 0.0]);
    let mut bounds = Vec::with_capacity(n);
    for b in &boxes[..n] {
        let axis = b.b - b.a;
        let side = Vec2::new(-axis.y, axis.x).normalize_or_zero() * b.half;
        let pad = Vec2::splat(FALL);
        let lo = b.a.min(b.b) - side.abs() - pad;
        let hi = b.a.max(b.b) + side.abs() + pad;
        out.push([b.a.x, b.a.y, b.b.x, b.b.y]);
        out.push([b.half, b.floor, b.ceiling, b.pitch]);
        out.push([lo.x, lo.y, hi.x, hi.y]);
        bounds.push((lo, hi));
    }
    out.resize(GRID_AT, [0.0; 4]);
    let mut masks = [0u32; GRID * GRID];
    let mut header = [0.0; 4];
    if let Some(&(first_lo, first_hi)) = bounds.first() {
        let (lo, hi) = bounds
            .iter()
            .fold((first_lo, first_hi), |(l, h), &(bl, bh)| {
                (l.min(bl), h.max(bh))
            });
        let inv = Vec2::splat(GRID as f32) / (hi - lo).max(Vec2::splat(1e-3));
        header = [lo.x, lo.y, inv.x, inv.y];
        let cell = |p: Vec2| {
            ((p - lo) * inv)
                .floor()
                .clamp(Vec2::ZERO, Vec2::splat(GRID as f32 - 1.0))
        };
        for (i, &(bl, bh)) in bounds.iter().enumerate() {
            // A cell more on each side: the GPU's floor of a point on a bound may land a cell over.
            let (c0, c1) = (cell(bl) - Vec2::ONE, cell(bh) + Vec2::ONE);
            let (c0, c1) = (c0.max(Vec2::ZERO), c1.min(Vec2::splat(GRID as f32 - 1.0)));
            for z in c0.y as usize..=c1.y as usize {
                for x in c0.x as usize..=c1.x as usize {
                    masks[z * GRID + x] |= 1 << i;
                }
            }
        }
    }
    out.push(header);
    for pair in masks.chunks(2) {
        let half = |m: u32| [(m & 0xffff) as f32, (m >> 16) as f32];
        let [a, b] = half(pair[0]);
        let [c, d] = half(pair[1]);
        out.push([a, b, c, d]);
    }
    out
}

/// The buffer for `boxes`.
pub fn buffer(boxes: &[ShelterBox]) -> ShaderBuffer {
    ShaderBuffer::new(words(boxes), default())
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How sheltered the surface point `p` is under the buffer `words`, 0..1: `shelter.wesl` `cover`,
/// through the grid cell under `p`.
pub fn cover(p: Vec3, words: &[[f32; 4]]) -> f32 {
    let count = words.first().map_or(0, |h| h[0].to_bits() as usize);
    if count == 0 {
        return 0.0;
    }
    let g = words[GRID_AT];
    let cell = ((p.xz() - Vec2::new(g[0], g[1])) * Vec2::new(g[2], g[3])).floor();
    if cell.min_element() < 0.0 || cell.max_element() >= GRID as f32 {
        return 0.0;
    }
    let k = cell.y as usize * GRID + cell.x as usize;
    let w = words[GRID_AT + 1 + k / 2];
    let (l, h) = (w[(k % 2) * 2], w[(k % 2) * 2 + 1]);
    let mut m = l as u32 | (h as u32) << 16;
    let mut c: f32 = 0.0;
    while m != 0 {
        let i = m.trailing_zeros() as usize;
        m &= m - 1;
        c = c.max(box_cover(p, words, i));
    }
    c
}

/// Box `i`'s cover at `p`.
fn box_cover(p: Vec3, words: &[[f32; 4]], i: usize) -> f32 {
    {
        let [ab, lo, bounds] = [0, 1, 2].map(|k| words[1 + WORDS_PER_BOX * i + k]);
        if p.x < bounds[0] || p.z < bounds[1] || p.x > bounds[2] || p.z > bounds[3] {
            return 0.0;
        }
        if p.y < lo[1] - FLOOR_EPS || p.y > lo[2] {
            return 0.0;
        }
        let (a, b) = (Vec2::new(ab[0], ab[1]), Vec2::new(ab[2], ab[3]));
        let axis = b - a;
        let len = axis.length().max(1e-4);
        let d = axis / len;
        let rel = p.xz() - a;
        let along = rel.dot(d);
        let off = (rel.x * d.y - rel.y * d.x).abs();
        if p.y > lo[2] - lo[3] * off.min(lo[0]) {
            return 0.0;
        }
        let out = Vec2::new((-along).max(along - len).max(0.0), (off - lo[0]).max(0.0));
        1.0 - smoothstep(0.0, FALL, out.length())
    }
}

/// Inserts the empty buffer, so every material that binds it prepares from the first frame.
pub struct ShelterPlugin;

impl Plugin for ShelterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Assets<ShaderBuffer>>();
        app.world_mut()
            .resource_mut::<Assets<ShaderBuffer>>()
            .insert(SHELTERS.id(), buffer(&[]))
            .expect("fixed UUID");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roof() -> ShelterBox {
        ShelterBox {
            a: Vec2::new(-4.0, 0.0),
            b: Vec2::new(4.0, 0.0),
            half: 1.8,
            floor: 0.0,
            ceiling: 3.75,
            pitch: 0.9,
        }
    }

    #[test]
    fn the_buffer_is_fixed_size_with_a_count_header() {
        let empty = words(&[]);
        assert_eq!(empty.len(), WORDS);
        assert_eq!(empty[0][0].to_bits(), 0);
        assert!(empty.iter().all(|w| *w == [0.0; 4]), "open sky is all zero");
        let many = vec![roof(); MAX_SHELTERS + 5];
        let w = words(&many);
        assert_eq!(w.len(), empty.len());
        assert_eq!(w[0][0].to_bits() as usize, MAX_SHELTERS);
        assert_eq!(w[2], [1.8, 0.0, 3.75, 0.9]);
        assert_eq!(w[3], [-4.0 - FALL, -1.8 - FALL, 4.0 + FALL, 1.8 + FALL]);
        assert_eq!(cover(Vec3::new(0.0, 0.5, 0.0), &empty), 0.0);
    }

    #[test]
    fn cover_is_full_under_the_roof_and_eases_out_past_its_edge() {
        let w = words(&[roof()]);
        let at = |x: f32, y: f32, z: f32| cover(Vec3::new(x, y, z), &w);
        assert_eq!(at(0.0, 0.3, 0.0), 1.0, "under the ridge");
        assert_eq!(at(3.9, 0.3, 1.7), 1.0, "a corner, inside");
        assert_eq!(at(0.0, -0.4, 0.0), 1.0, "a little under the floor");
        assert_eq!(at(0.0, -0.6, 0.0), 0.0, "well under the floor");
        assert_eq!(at(0.0, 3.8, 0.0), 0.0, "on the roof");
        assert_eq!(
            at(0.0, 2.6, 1.5),
            0.0,
            "over the pitched underside: 3.75 - 0.9 * 1.5 = 2.4"
        );
        let mid = at(0.0, 0.3, 1.8 + FALL / 2.0);
        assert!(mid > 0.2 && mid < 0.8, "half way out: {mid}");
        assert_eq!(at(0.0, 0.3, 1.8 + FALL), 0.0, "past the fall");
        assert_eq!(at(4.0 + FALL + 0.01, 0.3, 0.0), 0.0, "past the end");
        let mut last = 1.0;
        for k in 0..=20 {
            let c = at(0.0, 0.3, 1.8 + FALL * k as f32 / 20.0);
            assert!(c <= last, "monotone: {c} after {last}");
            last = c;
        }
        // Beside the footprint the ceiling is the one at its edge, so the band is not cut by the
        // pitch (3.75 - 0.9 * 2.0 = 1.95 would drop a 2.0 m-high point out of it).
        assert!(
            at(0.0, 2.0, 1.8 + 0.1) > 0.5,
            "the band keeps the edge's ceiling"
        );
    }

    /// Every box, no grid: what the grid must reproduce exactly.
    fn brute(p: Vec3, w: &[[f32; 4]]) -> f32 {
        let count = w[0][0].to_bits() as usize;
        (0..count).map(|i| box_cover(p, w, i)).fold(0.0, f32::max)
    }

    #[test]
    fn the_grid_finds_every_box_that_covers_a_point() {
        // A row of skewed and pitched roofs of many sizes (the full 32), and a lone pair.
        let mut seed = 7u32;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let full: Vec<ShelterBox> = (0..MAX_SHELTERS + 4)
            .map(|i| {
                let a = Vec2::new(i as f32 * 9.0 - 140.0, rnd() * 60.0 - 30.0);
                ShelterBox {
                    a,
                    b: a + Vec2::new(rnd() * 12.0 - 6.0, rnd() * 12.0 - 6.0),
                    half: 0.5 + rnd() * 2.0,
                    floor: -3.0 + rnd() * 3.0,
                    ceiling: 1.0 + rnd() * 4.0,
                    pitch: rnd(),
                }
            })
            .collect();
        let pair = vec![
            roof(),
            ShelterBox {
                a: Vec2::new(30.0, 5.0),
                b: Vec2::new(31.0, 9.0),
                ..roof()
            },
        ];
        for boxes in [full, pair, vec![roof()]] {
            let w = words(&boxes);
            assert_eq!(w.len(), WORDS);
            let (mut hits, mut edges) = (0, 0);
            for _ in 0..20_000 {
                let p = Vec3::new(
                    rnd() * 340.0 - 170.0,
                    rnd() * 7.0 - 3.5,
                    rnd() * 90.0 - 45.0,
                );
                let c = cover(p, &w);
                assert_eq!(c, brute(p, &w), "at {p}");
                hits += usize::from(c == 1.0);
                edges += usize::from(c > 0.0 && c < 1.0);
            }
            // Points beside each box in its soft band, where a missed cell would show.
            for b in &boxes[..boxes.len().min(MAX_SHELTERS)] {
                let d = (b.b - b.a).normalize_or_zero();
                let n = Vec2::new(-d.y, d.x);
                for k in 0..=40 {
                    let t = k as f32 / 40.0;
                    for off in [b.half - 0.01, b.half + FALL * 0.5, b.half + FALL - 0.01] {
                        for s in [-1.0, 1.0] {
                            let xz = b.a.lerp(b.b, t) + n * off * s;
                            let p = Vec3::new(xz.x, b.floor + 0.1, xz.y);
                            assert_eq!(cover(p, &w), brute(p, &w), "edge at {p}");
                            edges += usize::from(brute(p, &w) > 0.0);
                        }
                    }
                }
            }
            assert!(
                hits > 0 && edges > 0,
                "the sample reached the boxes: {hits} {edges}"
            );
        }
    }

    #[test]
    fn the_shader_is_the_cpu_twin() {
        let src = include_str!("shelter.wesl");
        for needle in [
            format!("const SHELTER_FALL: f32 = {FALL};"),
            format!("const SHELTER_FLOOR_EPS: f32 = {FLOOR_EPS};"),
            "@binding(105)".to_string(),
            "shelters.boxes[3u * i + 2u]".to_string(),
            format!("const SHELTER_GRID: u32 = {GRID}u;"),
            format!("const SHELTER_GRID_AT: u32 = {}u;", GRID_AT - 1),
            "shelters.boxes[SHELTER_GRID_AT + 1u + k / 2u]".to_string(),
            "m &= m - 1u;".to_string(),
            "p.y < lo.y - SHELTER_FLOOR_EPS || p.y > lo.z".to_string(),
            "p.y > lo.z - lo.w * min(off, lo.x)".to_string(),
            "1.0 - smoothstep(0.0, SHELTER_FALL, length(out))".to_string(),
        ] {
            assert!(src.contains(&needle), "shelter.wesl: {needle}");
        }
        assert_eq!(WORDS_PER_BOX, 3);
        // Valid WGSL once Bevy's `constants` module gives the group a number.
        use wgpu::naga;
        let wgsl = src.replace("constants::MATERIAL_BIND_GROUP", "3");
        let module = naga::front::wgsl::parse_str(&wgsl).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}
