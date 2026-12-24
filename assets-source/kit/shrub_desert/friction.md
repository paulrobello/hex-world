# shrub_desert friction

1. **Blue-grey leaves read as frosted in engine.** The kit sky pushes a neutral grey-green toward blue.
   The palette moved to a warmer, yellower grey-green. One rebuild.
2. **One or two cards at the top of each shrub rendered near black.** The dome normal was blended with
   35% of the card's own face, so a card facing away from the sun got a normal below the horizon. The
   blend is now 20% face, with a stronger upward term. Proposed skill text (pitfalls.md, Leaves, foliage
   and LODs): "Look for single dark cards in the first in-engine shot: a card's own facing should carry
   no more than about a fifth of a dome normal."
3. **Editing a helper while its rebuild was queued cost a queue turn.** Provenance refused the shrub
   ("changed since the build; rebuild first"), correctly. Queue the rebuild, the provenance and the shots
   as one job, and do not sync sources until it ends. The host's turn lock is not first come, first
   served, so two queued jobs may run in either order. Proposed skill text (pitfalls.md, A remote scratch
   tree): "Chain a rebuild, its provenance and its shots in one queued job: the turn lock is not ordered."
4. **The shrub vanished past 150 m and no gate noticed.** Tile coverage is 0.22 (the skill asks for 0.5),
   stable per mip in the report, but a card a pixel wide averages below the 0.5 cutoff. LOD1 and LOD2 now
   carry a small opaque core in the same slot. Proposed skill text (gates.md, Alpha cards): "Shoot a
   sparse alpha-tested piece beyond 150 m and 400 m in engine: per-mip tile coverage does not show a card
   that has shrunk under a pixel. An opaque core in LOD1 and LOD2 holds the silhouette."
5. **`--kit_hooks autumn` ignores the evergreen flag**: it tags every foliage slot. Check an
   `EVERGREEN_PIECES` entry with `--season autumn` instead.
