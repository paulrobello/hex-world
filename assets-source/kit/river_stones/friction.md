# Friction: riverbank scatter props (river_stones, _b, _c, river_reeds, _b), 2026-10-26

1. **A stone-only piece fails the wind gate with the river slots' manifest flags.** Copying
   `river_straight_center`'s `river_stone` slot entry (`"wind": 0.5`) onto a piece with no blades
   fails `kit_gate` with "wind slots never sway (U = 0 everywhere)". Fix: the three stone clusters'
   `river_stone` slot carries no `wind`; the reed pieces keep it (their spikes are in that slot and
   sway with the stalks). 2 minutes. No skill change: the gate message names the fix.
2. **A prop on a slope floats or sinks with the scatter's ring-minimum stand.** `scatter::stand`
   seats a piece at the lowest height under its centre and a 0.3 m ring, 0.25 m under the centre on
   the river bank's slope, so a stone cluster spread round its pivot floated on the downhill side.
   Fix: the clusters are strung along +x within 0.2 m, the scatter lays +x along the bank's contour
   (`contour`) and seats bank props at the centre's own height. 10 minutes. Proposed skill text
   (pitfalls.md, scatter props): "A scatter prop for sloping ground (river banks, coast shelves)
   is laid out along one axis and placed along the slope's contour at its centre height; a round
   cluster on a slope floats on one side."
3. **Banding by distance from a lane polyline is off on bends.** `river_bend`'s network has one
   interior point, so its polyline cuts the 24 m arc by up to 0.8 m, more than the 1 m band. Fix:
   the band is the river profile's height under the centre (`bank_band`), exact on every layout.
   5 minutes. No skill change (scatter code, documented in `scatter.rs`).

# Friction: close-up rework of the water stones (nine pieces, `_water_stones.py`), 2026-12-28

1. **No granite set to sample.** Asphalt needs a tenfold gain and shows its cracks, gravel is cobbles, and
   rock_small's granite is baked into its own atlas in the `props` pack. World-space tiling would also break
   on a round stone, where `tile_frame` turns at a normal y of 0.5. One 1024 px atlas owned by river_stones and
   borrowed by the other eight costs one map set. No skill change: `_frost.py` already does this.
2. **A stone turned across a slope looks as if it stands on end.** The first build gave each stone a new yaw, and
   a 1 x 0.4 m stone lay down the river bank. Fix: the yaw `_bank_props.stone` gave it. 5 minutes.
3. **The kit draws an atlas's albedo at full strength.** Colour-only slots were tuned per family, so the seabed
   stones came out paler than their gravel and vanished from above. Fix: the manifest `color` on each unique
   slot. Proposed skill text (project.md, Textures): "Pieces that borrow one atlas can be set apart with the
   slot's `color`, which multiplies the albedo."
4. **A buried pebble is the scatter's seat, not its own depth.** `scatter::stand` puts the pivot at the lowest
   ground within 0.3 m, so on a slope the ground under a stone uphill is higher than the pivot. Proposed skill text
   (pitfalls.md, scatter props): "Lift a cluster's stones by slope x 0.3 m, put the small ones near the pivot, and
   assert each one's height above the ground at the steepest slope and any yaw (`_stones.check_beach`)."
5. **"Like rock_small" by eye was not like rock_small.** The first specks were 9 mm across at a contrast of 0.21,
   against 5.5 mm and 0.09 on the land rock, and the stones looked spotted like an egg. Fix: measure both albedos on
   their surfaces in metres, then use the land material's own noise scales. The specks also stretched 4 to 1 on the
   sides, because the atlas was painted for a 0.34 m side and the bank stones run 0.56 to 1.27 m down
   (`Master.side`). Proposed skill text (gates.md, Textures): "A piece that must match another is compared by grain
   size in mm, contrast and texel aspect on LOD0, not by eye alone."
6. **Swapping the manifest under a built binary does nothing.** `hex_render::kit_runtime::MANIFEST` is an `include_str!`,
   so a "before" run with the old manifest and GLB drew the old pads in the new slot colour, twice too bright. Fix:
   rebuild the binary after each manifest swap. Proposed skill text (pitfalls.md, captures): "A before shot whose
   manifest row differs needs its own cargo build."
