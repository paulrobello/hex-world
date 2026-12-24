# volcano: integration notes

Status: approved by the owner 2026-12-24 (VER1, VEQ1 and VEQ2, all O1). The references are
`assets-source/refs/volcano/ref-1..3`, approved by the owner 2026-12-24 (VQ1 O1): ref-1 is the modelling
reference, ref-2 is for crater rock and crust only, ref-3 is the eruption look only. The review sheet is
`sheet.jpg` (`review_sheet.py`: refs, EEVEE stills from `review_render.py`, engine shots from
`make shots-volcano`).

## The piece

- **Pipeline**: massif_granite's (`_massif.build`), driven from the family file
  `scripts/blender/kit/_volcano.py`. No approved helper is edited. The footprint (flower outline, ring,
  skirt, anchors) is the massif's own.
- **Form**: one analytic heightfield (`mass`): a concave cone, an open crater, erosion gullies and three
  channels at runtime bearings 0, 120 and 240 degrees, ending in lumpy black tongues. The massif's slab
  volume and seams do not suit a smooth cone, so each rock LOD is a constrained Delaunay mesh of the
  heightfield with points added where the error is largest.
- **UVs**: the rock is unrolled on an area-preserving disc, so LOD1 samples LOD0's texels. LOD2 has its
  own block.
- **Ash**: thin crescents along the foot between the tongues, in the pipeline's `scree` slot.
- **Masks**: inside the crater R is 0 and G is 0.02 (0 would mean unbaked), so no snow or wetness shows
  there. The cone takes both.

## The lava part and its contract

- Nodes `volcano_lava_lod0..2` stand on the pivot. Each LOD's rock holds the lava strip's own triangles,
  and the lava is those triangles moved off the rock along their normals.
- UV_0.x runs 0 to 1 across a ribbon. UV_0.y is s: 0 on the vent's axis, 0.2 at the lip, 1 at the end.
- The contract does not define UV_0.x on the crater disc. It is 0.5 with a 0.05 swing by bearing.
- Ribbons start at the disc's rim (3.6 m out) and climb the crater wall through the notch, so s has no gap
  between the disc and the lip.
- Three kit gate tests read the shipped GLB: `volcano_lava_keeps_the_eruption_contract`,
  `gate_catches_lava_off_its_contract` and `volcano_vent_constants_match_the_glb`.
- The part spawns hidden, tagged `VolcanoLava`, with no material and no shadow. The spawn code in
  `play.rs`, `chunks.rs` and `kit_scene.rs` is the eruption runtime branch's own, less its stand-in mesh.

## Registration

- `data/tiles/volcano.ron`: biome Grass, 18 Grass outer edges, the massif's scatter rules,
  `look_period: Some(6)`, raisable. The picker lists it right after the mountain.
- `data/pieces.ron`: the mountain's shape of entry, `volcano_cap` beside every `mountain_cap` floor slot,
  and a `footprint_obstacles` row measured by `walk_parts.py`, so the walker stops at the cone's foot.
- Spruce keep to `scatter::VOLCANO_PINE_BAND` on the flat meadow, off the rock, ash and lava.
- `kit_scene::block_landforms` places it at (-8, 7).

## Measured (bake-report.json)

| Value | Contract or budget | Measured |
|---|---|---|
| Triangles, lava included | 12,000 / 50% / 15% | 11,835 / 5,544 (46.8%) / 1,633 (13.8%) |
| Lava triangles | none given | 1,222 / 304 / 57 |
| Lip height (mean between notches) | 28 m | 28.01 m, 27.80 to 28.15 round the lip |
| Lip radius | 6.5 m | 6.50 m |
| Crater floor | 21 m | 21.00 m |
| Channel bearings | 0, 120, 240 degrees | 0, 120, 240 degrees |
| Tongue reach | within 35 m | 34.4 m, the lava on it 32.4 m |
| Lava over the rock it covers | 5 to 10 cm | 6.1 to 8.4 cm (LOD0), 6.9 to 8.0 (LOD1), 7.4 to 7.6 (LOD2) |
| Flat meadow inside the notches | about 5 m | 4.5 m |
| Texel density, rock median | 20 px/m | 20.2 (LOD0), 20.1 (LOD1), 4.8 (LOD2) |

- **Clearance is read square to the rock triangle each lava triangle covers, which is an interpretation of the
  contract.** By distance to the nearest rock of any kind it does not hold: along a ribbon's edge the bank
  comes within 1.8 cm at LOD0, 1.0 cm at LOD1 and 2.7 cm at LOD2. No lava sample lies under any rock.
- The 4.5 m at the notches is meadow clear of rock. The low grass apron inside it starts to rise 29.5 m out.
- The side facing away from the sun renders nearly black in game (`volcano-back.jpg`).
- The notch each channel leaves the crater by is 26.3 m high, 1.7 m under the lip.
- The texel floor of 20 px/m holds by 1%, so any growth in the rock's area breaks it.
