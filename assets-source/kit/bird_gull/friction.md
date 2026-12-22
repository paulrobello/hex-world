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
