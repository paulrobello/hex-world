# harbor friction

1. **The breakwater crossed the hex border at the first layout (about 5 min).** The first plan put
   the quay at s 4 and a 7 m breakwater arc round (s 4, a -2), which reached 1.1 m from edge 0 and
   left too little water at the quay (0.59 m). Fix: a small Python sweep of quay s against arc
   centre, radius and end angle (border distance and depth per option), then the quay at s 5
   (1.15 m deep), the arc at radius 6.2 about (5, -1) to 130 degrees (2.5 m inside the border).
   Skill: none (piece geometry).
2. **The turf bank met the grass edges at a slant (about 10 min).** The bank runs to s -8.3 to tuck
   under the base's grass, but on edges 3 and 4 the hex narrows there, so a bank at |a| <= A_END
   crossed the border. Fix: the bank's half width is min(A_END, 2 (APOTHEM - 0.4 + cos30 s)), the
   inward distance of the grass edges. Two wrong formulas first. Skill: none.
3. **`kit-provenance` cannot run in a scratch tree without `.git` (about 3 min).** Its middle step
   runs the kit gate, and `no_kit_artifacts_outside_the_manifest` calls `git ls-files`, which fails
   in the rsync'd MiniMac tree (`--exclude .git` per the remote recipe). Fix: ran the kit gate in the
   worktree (green), then the recipe's other three steps on MiniMac by hand (`kit-provenance.mjs
   --check`, `kit_render.py`, `kit-provenance.mjs --validated ...`). Skill: proposed text below.
4. **A review-folder citation fails the kit gate until the sheet lands (2 min).**
   `provenance_notes_cite_only_committed_files` rejects `approvals.json` naming
   `docs/checkpoints/harbor/` before that folder is committed. Fix: commit the sheet before the
   approvals note, or run `make checkall` after. Skill: none (the gate is right).
5. **A new tile moved pins in five crates again (about 10 min).** As the lighthouse's friction 6:
   hex-core `catalog.rs` BUILTIN_TILES, the F1 table and its length, the coast count;
   `AWAITING_THUMBNAILS`; hex-play catalog size, `grass_slots_are_the_grass_sets_minus_foliage` (a
   new `grass` slot), the coast-bed edge count and seam pair counts; hex-app picker order and thumb
   stage count; web/ui `TILE_NAMES`, the audio family and slosh rows; `make ui-schema`. Skill: the
   lighthouse's proposed text covers it; add "a new `tileable: grass` slot moves
   `grass_slots_are_the_grass_sets_minus_foliage`".

6. **`lib/still.py` cannot bind a `unique` slot (5 min).** `bind` reads `slot["color"]` for any slot
   that is not tileable, so a piece with baked unique maps (the portal, the viaduct, this harbour)
   raises KeyError. Fix: `docs/checkpoints/harbor/still.py` wraps `still.bind` and binds the piece's
   albedo, ORM and normal on UV0 for `unique` slots. Skill: proposed lib fix below.
7. **The store went in at the wrong yaw and height (about 10 min).** The first tile placed
   house_cottage_b at yaw 330 and y 0: its door faced edge 5, not the quay, its back corner hung over the
   falling turf bank, and 0.3 m of plinth was buried in the apron flags (the quoins ran into the paving
   in the close-up). A hero's +x goes to (cos yaw, sin yaw) in runtime (x, z), so seaward on
   beach_base (0.866, 0.5) is yaw 30. Fix: yaw 30, y 0.3 (`HeroProp.y`, as the station shelter),
   placed so its box and porch sit wholly on the apron. Skill: none (a check of the corners in (s, a)
   before placing).

## Proposed skill text

pitfalls.md, "A remote scratch tree (MiniMac over ssh)": add "`make kit-provenance` runs the kit gate,
whose `no_kit_artifacts_outside_the_manifest` needs `git ls-files`, so it fails in a tree copied
without `.git`. Run the kit gate in the worktree, then on the remote host the recipe's three other
steps: `node scripts/assets/kit-provenance.mjs <id> --refs <refs> --stage target/kit-stage/<id>
--check`, the pinned Blender on `scripts/blender/kit_render.py -- <id>`, and `kit-provenance.mjs`
again with `--validated` and the Makefile's check list (harbour, 2026-12-21)."

lib-contracts.md / `scripts/blender/lib/still.py`: "`bind` handles colour and tileable slots only; give
it a `unique` branch (albedo x ORM R on UV0, ORM G roughness, the normal map through a Normal Map node
on UVMap) so review stills of baked pieces do not need a per-sheet wrapper (harbour, 2026-12-21)."
