# crater_pool friction log

The crater's entries (the rising-ground assumption, the skirt depth, horns, the ray cage, the
aprons) are in `assets-source/kit/crater/friction.md`; this piece inherits their fixes.

1. **A pool on the crater's own floor was too shallow to read.** `_crater`'s `POOL` sketch (floor
   D 2.95, a flooded hollow) gave a basin about 0.06 m deep at the waterline radius and a shore
   ragged by ±0.10 m around the ring, which the engine's analytic water would have shown as a
   wandering, puddle-thin edge. Fix: a new family file, `_crater_pool.py`, cuts an analytic dish
   into a raised floor (D 2.7) and the engine draws over the same profile. Lost: 15 min (a numeric
   spike, no bake).
2. **The floor hold lifted the whole border.** Holding the floor over the waterline everywhere
   tripped `_crater.configure`'s "the bowl reaches the border" check. Fix: the hold fades out from
   R + 2 to R + 3.5 m. Lost: 5 min.
3. **The ledges' gravel aprons reached the basin.** `fan_lift` raised the shore 0.2 m off the
   profile. Fix: the aprons fade out from R + 0.6 to R + 1.6 m. Lost: 5 min.
4. **A steep bank failed the walker's slope limit.** The first bank climbed quadratically past
   R + 2 m (gradient up to 7.9 where it met the inner slope), so `walker_climbs_the_landforms`
   found ground at gradient 2.85 (limit 2). Fix: the bank eases to gradient 1 past R + 1 m. Lost:
   one bake, 5 min. Proposed `pitfalls.md` text, Landforms: "A cut into a landform's ground keeps
   its sides under gradient 2 (the walker's limit) on the cap and scree, measured on the LOD0."
5. **A hull joined two ledges across the pool.** `walk_measure.py`'s per-island hull spanned the
   gap between two blocks, a 37 m² obstacle over the basin. Fix: its optional `split` argument cuts
   an island whose hull covers over 1.3 times its cells. Lost: 10 min. No skill change.
