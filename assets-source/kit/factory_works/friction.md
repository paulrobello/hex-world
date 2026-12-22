# factory friction (factory_works, factory_yard, brick)

Finishing pass (2026-12-21), from the branch a stopped agent left: generators, a MiniMac bake and an
unverified registration commit.

1. **The registration commit did not compile (about 5 min).** It added `factory` to the F1 table,
   `catalog.rs`, `world.rs`, the thumbs list and `AWAITING_THUMBNAILS`, but left three counts behind:
   the F1 array length (54), the play catalog size (`every_mvp_tile_resolves_and_biomes_index`, 54)
   and the thumbs stage count (54 + 261). Fix: 55, 55 and 55 + 267 (six distinct rotations). The
   regenerated `bridge-schema.json` matched the committed edit byte for byte. Skill: the harbour's
   friction 5 already lists these pins; no new text.
2. **Provenance needs a git checkout on the remote host (about 5 min).** The scratch bake tree had
   no `.git`, so `kit-provenance` failed in `no_kit_artifacts_outside_the_manifest` (`git ls-files`),
   as the harbour's friction 3. Fix: a git bundle of the branch cloned on MiniMac, seeded with the
   scratch tree's `target/`, KTX tools and node_modules by `cp -c -R`; provenance, kit-check, shots
   and checkall then ran there unchanged. Skill: `pitfalls.md`, "A remote scratch tree", now gives
   this recipe.
3. **The approvals notes cite `docs/checkpoints/factory/` (1 min).** `citations_must_be_committed_files`
   needs that folder tracked before `kit-check`, so the shot script was committed first. Skill: none
   (the harbour's friction 4 records it).
4. **An orbit camera aimed up at the chimney showed the void above the world (2 min).** In these
   native play captures every orbit frame is black above the horizon while the walk-mode frames draw
   the sky and clouds, so the "chimney against the sky" view was taken from the walker's eye on the
   road instead (cause not investigated). Skill: none.
5. **Catalog position decides the number keys (about 40 min with re-seeding).** The registration put
   `factory` after `bakery`, so beside a road end the Fits list ran meadow ... bakery, factory and
   Road straight fell to row 10, past the nine numbered rows: `e2e/ui.mjs` died on
   `keyboard.press("")`. Fix: the factory follows `road_junction` in `catalog.rs`, the F1 table,
   the `world.rs` frontier list and the thumbs list, then `make ui-schema`. Every seeded catalog walk
   reshuffles with it: hex-sim `cars_never_leave_the_road_graph` (seed 4 drew 0 car-ticks with the
   factory after the bakery, 4,596 after the roads) and hex-app
   `mirror_matches_from_world_after_random_edits` (no car in seeds 0..24 after the roads; widened to
   0..64). Probe every seed with an appended `#[ignore]` test rather than guessing. Skill:
   `references/dispatch.md` item 12, "A new tile's catalog position".
6. **ui-e2e on main is already red (about 30 min to baseline).** At 14fae16 (main before the
   factory) `persist.mjs` (Worlds sheet bar overlap at 1280 px, two checks), `saves-ui.mjs`
   (harbour-town newer-file panel and the format line, eight checks) and `ui.mjs` (Beach Curve R
   turns, from "the tag reads Rotation 1 of 4" on) fail, and `audio.mjs` and `ui.mjs` hang in
   `browser.close()` after their last check (killed by pid). The branch fails the same checks and
   nothing else. Skill: none (main's e2e; for the orchestrator).
7. **The owner's 2026-12-21 review: the chimney into the works, the string course and the walker
   (about 2.5 h).** The yard's freestanding 25 m chimney "just going to the ground" moved into the
   works as a stack engaged at the back of the east gable. Under the 1,500-tri prop budget it is a 12/8/6
   segment lathe with flush bands (the old 24-segment chimney was 888 tris alone), and the lathe skips
   every quad whose four corners are inside the building (`_factory.lathe(hidden=...)`). Its UV strip
   and the `shaft` and `soot` slots moved from the yard's manifest entry to the works'. The string
   course cut through the cart doors' arch. It now rises to 3.36 m, above every lower keystone and
   below the upper sills, and on the east gable it stops against the surround's outer chords with
   slanted ends (`string_cuts`). The walker stood 8 cm under the yard's setts because the yard is an
   obstacle hero, and only `Ground` heroes and ground pieces make walk ground. A `Ground` yard would
   have to sit at the tile origin, and the walker ignores a ground piece's collider, so its walls would
   stop blocking. Fix: a `walk_floors` table in `data/pieces.ron` (tile, rect, top) that the walk
   ground maxes with the surface, checked against the LOD0 setts by `walk_floors_match_the_kit`.
   Declared parts for the walls and the stack now have to hold their LOD0 vertices
   (`factory_parts_hold_the_works_stack_and_yard_walls`). The first yard row stopped 5 cm short of
   the stone coping at the west end. Skill: none (piece geometry and data; the lathe culling is local
   to `_factory.py`).
