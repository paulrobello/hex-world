# mountain: integration notes

Status: built on the agent branch. The owner reviewed it on 2026-12-22 and asked for one change,
MQ5 O2 (wider snow toward ref-2), which is rebuilt and re-shot here, pending the owner's look. The references are
`assets-source/refs/mountain/ref-1..3`, approved by the owner 2026-12-21 (PQ17 O1). The review
sheet is `sheet.jpg` (refs, headless EEVEE stills from `review_render.py`, engine shots from
`make shots-mountain`). Thumbnails come from the orchestrator's `make thumbs` run on the MiniMac
M6 reference, so the tile is listed in `AWAITING_THUMBNAILS`.

## The piece

- **Pipeline**: massif_granite's (`_massif.build`), driven from the family file
  `scripts/blender/kit/_mountain.py`, as `_hills.py` and `_crater.py` drive it. No approved helper
  is edited. The footprint geometry (flower outline, ring, anchors, flank) is the massif's own.
- **Form**: a concave summit cone 26 m in foot radius, three knife-edged ridges at bearings -98,
  24 and 146 degrees, and one couloir halfway between each pair. Each couloir is cut to 55% of
  the rock's rise and spills a scree fan onto the grass. Low ridged-noise buttresses (1.5 m) sit
  on the faces. The rock foot is 17-24 m out, about 10 m up the grass flank, which eases to tile
  level at every outer edge.
- **Rock**: the massif's slab-faceted volume with bigger, flatter slabs for a 61 m form (5 m
  spacing, 0.35 m lift, 4 degree tilt). The granite is the approved massif granite with its
  lichen colour fading to bare grey from 22 m up (ref-1), done as a saturation cut in the family
  shader.
- **Measured** (bake-report.json): LOD0 top 61.48 m (`hex_play::play::MOUNTAIN_PEAK`), rock reach
  29.93 m. Tris per LOD are 10,361 / 4,714 / 1,416: the hero budget is 12,000, LOD1 is 45.5% (at
  most 50%) and LOD2 is 13.7% (at most 15%). The unique texel density is a 17.84 px/m median on
  the LOD0 rock and 17.2 on LOD1.
- **Texel floor**: the kit gate floor is scoped to the mountain at 15 px/m
  (`MOUNTAIN_TEXEL_MIN_PX_PER_M`), as A54 scoped the massif's to 20. This is pending the owner's
  ruling (open question Q1 in the report).

## The permanent snow cap and the winter cover

- The runtime winter cover (`kit_material.wesl`) mixes toward linear (0.90, 0.92, 0.95) at
  roughness 0.55, by `lying * masks.R * smoothstep(0.55, 0.85, N.y)`. masks.R is only a capacity,
  so it cannot show snow in summer.
- The cap is therefore baked into albedo and roughness. The high poly carries a point attribute
  `snowcap` (`snow_field`): broken snow fields on the upper faces and ledges from 27 m
  (smooth-mass normal z 0.24-0.34), and couloir tongues from 8 m, keyed on the smooth mass slope
  (the carved facets are steep almost everywhere), streaked with rock ribs, bare on the ridge
  crests, with a hard edge.
- Owner MQ5 O2 (2026-12-22) widened the cap toward ref-2. Before, the snow lay on the ledges from
  30 m and in the couloirs from 19 m, on 6.9% of the high poly's vertices above the grass (4.9%
  of all its vertices, the buried foot included). After, it lies on 23.1% of them (16.3% of all).
  A first pass at 26.9% laid near-solid sheets on the sunlit upper face, so the second keeps more
  granite between the upper fields and runs the couloirs lower. The sheet's last two rows pair
  ref-2 with the snow before and after.
- The shader mixes the runtime snow white and roughness in by that attribute. The baked cap
  texels measure linear (0.894, 0.919, 0.945), within 0.6% of the runtime white.
- After the bake, `dress_masks` sets masks R to 1 and G to 0.05 on the cap texels (9.9% of the
  masks, 2.6% before MQ5 O2).
- Effect in winter: the cover lays the same white over the cap, so it neither changes colour nor
  shows a seam, and the up-facing bare rock around it whitens as it does on every other piece.
  Rain leaves the cap's colour alone.

## Registration

- `data/tiles/mountain.ron`: biome Grass, 6 Grass edges and 18 Grass outer edges, the massif's
  scatter rules, `look_period: Some(6)`, raisable. The catalog lists it after the crater as a lone
  picker entry, past the number-keyed rows.
- `data/pieces.ron`: the entry is the massif's shape (label Rock, rise Building 2, showcase
  Placed). `mountain_cap` joins every floor-slot list that names `massif_granite_cap`.
- Manifest slots: `mountain_cap` (tileable grass, masks), `mountain_rock` and `mountain_scree`
  (unique, masks) and `mountain_skirt` (soil, colour 2.5). Pack and kind are both hero.
- Per-tile mega peaks replace the single massif peak: `MEGA_PEAKS`, `mega_peak(tile)` and
  `MAX_MEGA_PEAK`. Pointer picking (`PICK_PLANES`), the orbit pivot (`top_of`) and the boids'
  sky band read them. The thumbnail footprint pose frames the 61 m peak unchanged.
- Scatter:
  - The mountain's spruce keep to `MOUNTAIN_PINE_BAND`, 21-30 m from the centre.
  - The massif keeps `PINE_BAND`, 17-28 m.
  - `mountain_rock` and `mountain_scree` are excluded slots.
- Showcase: `kit_scene::block_landforms` places it at (-7, 2), two clear cells from the massif.
- HUD: the tile is named "Snow-capped mountain" and uses the meadow placement stinger. The bridge
  schema is regenerated.
- Seeded walks: `cars_never_leave_the_road_graph` (seeds 1, 2, 4) and hex-app
  `mirror_matches_from_world_after_random_edits` still pass with the 57-tile catalog.
