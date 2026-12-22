# bird_gull: the harbour's herring gulls (owner review)

Pending owner approval. The gull is built from the approved references (GQ1 O1,
`assets-source/refs/gull`: ref-1 glide and ref-3 perched as the model, ref-2 for the wing planform).

`sheet.jpg` puts the three references beside the textured EEVEE stills and the in-engine shots. The
in-engine shots ran on MiniMac with `gull.json`, the `harbor-runtime` world (harbour, lighthouse,
beach and 18 ocean tiles), `--scenario play --tilt off --clock fixed --water_clock fixed`. Rebuild
the sheet with `python3 docs/checkpoints/bird_gull/sheet.py <shots dir>`.

## What changed

- **Piece.** `bird_gull` (`scripts/blender/kit/bird_gull.py`) is a 0.60 m long, 1.40 m span herring
  gull. It has a white head and body, a silver-grey mantle and upper wing, black outer primaries with
  white mirrors, a white trailing edge, white underwing and tail, and a yellow bill with the red
  gonys spot. Its eye is pale with an orange ring. The tris per LOD are 184, 74 and 22. It is drawn
  at 1.3x, so it reads as the largest bird in the world.
- **Where gulls fly.** Up to two flocks of 12 (one per 8 sea tiles) fly over the sea tiles' box at
  9-20 m, below the songbirds' 22-44 m. They mostly glide with slow beats.
- **Where gulls perch.** Gulls alone take the harbour's 12 perches: the seven bollard caps and five
  points on the store's ridge. They face the sea, so the ridge gulls sit across it. A world that opens
  with the harbour opens with the gulls landing, and they sit until 22 s and then launch together, on
  the same 36 s wave as the oaks.
- **Inland birds are unchanged.** Starlings and goldfinches keep their slots, flocks and species
  alternation, and they no longer sit on the harbour. Gulls take the top two flocks of the bird
  budget, which no tier uses (`gull_slots_stay_clear_of_birds_and_fish`).
- **Perched pose.** Perched gulls fold their wings back over the tail (the sweep fold, ref-3), with
  the wingtips crossing just past the tail.

## Owner questions

**GLQ1. Approve the gull's look and size?** Its colour blocks follow ref-1 and ref-3, and it is drawn
at 1.3x (about 0.8 m long and 1.8 m across on screen).
- O1: approve as built.
- O2: approve the look but draw it bigger or smaller (name a scale).
- O3: change the look (say what).

Recommendation: O1. Five gulls fit the store ridge 0.9 m apart without overlapping. One thing to
look at: on a bollard the 0.8 m gull overhangs the cap (about 0.35 m across) at both ends, so from a
low, side-on camera (`gl-perch-bollard-close.jpg`) it reads as a white wedge on the post. From the
strategic camera (`gl-perch-bollards.jpg`) it reads as a gull on a post. O2 at 1.0x would shorten
the overhang to about 0.66 m.

**GLQ2. Legs?** The perched gull sits on its belly with no legs, like the starling and goldfinch.
Ref-3 stands on pink legs.
- O1: keep it legless. Legs are 2-4 px at play distance, and it matches the other birds.
- O2: add short pink legs to LOD0 and LOD1 (about 12 more tris, and a rebuild).

Recommendation: O1, because legs only show in a close photo-mode shot.

**GLQ3. How many gulls?** There is one flock of 12 per 8 sea tiles (coast, mouth, ocean and the
harbour), up to two flocks (24). A world with no sea has none. A sea world without a harbour still
has gulls in the air, with nowhere to perch.
- O1: as built.
- O2: gulls only when the world has a harbour.
- O3: more flocks for larger seas (name a cap).

Recommendation: O1. The coast reads as a coast even before the harbour is placed.

**GLQ4. Other perches?** Gulls perch only on the harbour today. The lighthouse gallery and the
beach are candidates.
- O1: the harbour only.
- O2: add the lighthouse gallery rail (new perch points, a small follow-up).
- O3: add gulls standing on the beach (needs legs, so GLQ2 O2, and a new ground-perch mode).

Recommendation: O1 for this merge, and file O2 as a follow-up if wanted.

**GLQ5. Should harbour perches face the sea?** All 12 harbour perches face out to sea, so the ridge
gulls sit across the ridge rather than along it. That matches how gulls sit into the wind on a
quay.
- O1: face the sea (as built).
- O2: face along the ridge and bollard line.

Recommendation: O1.

## Evidence

The `.json` files are the state dumps (`boids.gulls`, `boids.gulls_roosting`) at the moments shown,
`picks.json` records which glide frame the sheet uses, and `assets-source/kit/bird_gull/renders/`
holds the six-view stills and `vs_ref*.jpg`.
