# The birds up close (owner review)

Pending owner approval. BDQ1 O1 and BDQ2 O1 (2026-12-28): the gull, goldfinch and starling reworked for close range, and
short pink legs on the perched gull. "Before" is `p8-boid-ao` (e449666).

- `gull.jpg`, `goldfinch.jpg`, `starling.jpg`: each bird from about 1.2 to 1.6 m, before over after.
- `gull-legs.jpg`: the feet on a bollard and on the store's ridge.
- `gull-flight.jpg`: gulls in flight from below, with no legs. The flock flies its own way in each run, so these are
  different birds and moments.
- `play-distance.jpg`: the same birds at normal play distance.

## What was wrong

- **Stripes.** They were painted. The body's feather rows were a wave along the body's length alone, in the colour and in
  the normal map, so they ran round it as rings. The ripple in the shipped maps has the same period as the rows (gull
  7.4 texels). The bakes, normals and tangents were sound.
- **Notches.** The vertex shader folds only wing vertices whose weight is above 0. The wing's root sat inside the shoulder
  hinge, so its weight was 0: it stayed spread while the rest folded, and the strip between them tore open.

## What changed

| | LOD0 | LOD1 | LOD2 |
|---|---|---|---|
| Before, each bird | 184 | 74 | 22 |
| Gull | 318 | 86 | 22 |
| Goldfinch, starling | 298 | 86 | 22 |

- The body has up to 14 sides and 13 stations, and no rows. Colours, markings and display size are the same, except that
  the starling's breast colour meets the blue head in a slope, not a step.
- The wing is arched, and its root is sunk into the flank and folds with it.
- The perched gull stands on its feet: its body sits 5 cm higher over the perch than before. The legs draw on the perch
  only. The feet touch all 12 harbour perches and sink into none (`gull_feet_stand_on_the_harbour_perches`).

## Owner questions

- **BCQ1.** Approve the three birds up close? O1 approve (recommended) / O2 change something.
- **BCQ2.** The starling's rust breast met its blue head in a hard step behind the cheek, and now meets it in a slope. This
  is the one marking that changed. O1 keep the slope (recommended, nearer to ref-3) / O2 bring back the step.
- **BCQ3.** The gull's bill is slimmer where it joins the face than before, nearer to ref-3. O1 keep (recommended) / O2 the
  heavier bill.

## Rebuild

Build the two trees into separate cargo target directories: a shared one returned the first tree's binary for the second.
`make_shots.py` writes `oak.json` and `harbour.json` and names the run flags. `sheets.py` builds the sheets.
