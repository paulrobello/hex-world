# bird_gull friction log

Third boid bird and the first sea bird. Builder `scripts/blender/kit/_fauna.py` (imported unedited,
so the starling, goldfinch, trout and mackerel stay current; the gull overrides `_fauna.AO_DIST` from
its own generator), sheets `scripts/blender/fauna_sheet.py`.

1. **The brief pointed at the wrong rig.** It named `hex_render::animal::RIGS` and
   `rigs_match_the_bake_reports` as the bird rig pattern; those are the cow and sheep leg rigs, and a
   bird there fails `animal_pieces_carry_motion_data_in_every_lod`. A boid bird's rig is its
   TEXCOORD_1 weights (U wing, V tail) plus the root extras `boid` contract, mirrored by a
   `hex_play::boids::BirdPiece` and checked by `boid_contract_matches_the_glb_extras`. Proposed skill
   text (`SKILL.md`, fauna): "A boid's rig is TEXCOORD_1 and the extras `boid` contract
   (`boids::BIRDS`/`FISH`), never `animal::RIGS`." Lost about 5 minutes.
2. **The songbird roll fold does not fit a long wing.** The starling and goldfinch fold by rolling
   each wing down along the flank; a 0.70 m gull wing rolled that way hangs far below the belly. The
   gull uses a new sweep fold (`fold.mode = "sweep"`: each wing swings back over the tail with its
   chord standing on the flank, wingtips crossing past the tail as in ref-3), applied in
   `boid_material.wesl` only for the gull form, with its Jacobian cofactor for normals, and in
   `fauna_sheet.py`. Checked on CPU silhouettes before the bake. Lost about 25 minutes.
3. **`fauna_sheet.py` read `refs/birds` for every bird and framed for a 0.40 m span.** It now reads
   each bird's own refs folder (root extras `refs`) and scales its frames by the span; the
   starling-beside-it pair runs only for songbird-sized birds. Not a hashed generator dep, so no
   piece goes stale. Lost about 10 minutes.
4. **The gulls need their own slots, sky and perches.** `fly()` coheres over `0..birds` and flocks
   alternate species by a 2-way modulo, so making the gull a third species would have changed every
   inland flock. Gulls instead take the top two flocks of the budget, which every tier leaves idle
   (`gull_slots_stay_clear_of_birds_and_fish`), fly their own pass (`fly_gull`) over the sea tiles'
   box at 9-20 m, and alone take the harbour's perches. No skill change (runtime design). Lost about
   15 minutes.
5. **A fresh MiniMac clone could not fetch KTX.** `make kit-compress` failed in `fetch-tools` once
   (curl 28, no route to github.com for 75 s), then the same fetch worked a minute later. A transient
   network failure, not a defect; rerunning `bash scripts/fetch-ktx.sh` fixed it. Lost about 3
   minutes.
6. **Perch shots before the roost lands show empty perches.** A world that opens with the harbour
   pulls its gulls onto the perches over the first 8 s (`APPROACH`), so a perch shot at 5 s showed
   bare bollards. Shoot perches after 10 s and the launch after 22 s, as `harbor-rt.json` does.
   Lost about 5 minutes.

## Close-range rework, 2026-12-28

1. **The stripes were painted, not shaded.** The body's "soft scallops" were a cosine of f alone, so they
   ran round the body as rings, in the albedo and in the height the normal map comes from (measured: the
   maps' ripple period equals the row spacing). At play distance the mips hid them. A row pattern on a body
   of revolution always reads as ribs up close: leave it out, or break it along the arc too.
2. **The notch was a wing root with weight 0.** The vertex shader poses only U > 0. The root vertices sat
   inside the hinge (|x| < HINGE_X), so their U clipped to 0 and they stayed in the glide pose while the
   next row folded away. `_fauna_bird.U_MIN` keeps U at 0.004 or more on every wing vertex, and
   `gull_feet_stand_on_the_harbour_perches` checks it on the shipped GLBs. Proposed skill text
   (`pitfalls.md`): "A boid's wing vertices all need U > 0, the root included."
3. **A flat wing cannot fold onto a round flank.** Moving the root alone left the plate cutting through the
   body. The root drop and the arch were solved against the body's stations so the folded inner wing stands
   0 to 13 mm outside it, with its front edge and root sunk.
4. **One cargo target directory for two source trees returned the wrong binary.** The "after" build finished in
   0.2 s and was the "before" program, so the first captures had the new model at the old perch height (legs
   sunk in the bollard). Compare the two binaries' hashes before shooting a before and after pair.
5. **`kit-provenance` needs a git checkout.** `no_kit_artifacts_outside_the_manifest` runs `git ls-files`, so an
   rsynced tree without `.git` fails it; `git init` and `git add` there is enough.
6. **A CPU preview saved the GPU.** Posing the staged GLB in numpy with the shader's own formulas shows a
   fold in half a second. It must draw both windings, since the material is double-sided.
