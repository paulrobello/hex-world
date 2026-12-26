# Swamp props: notes for the ground

Land the six pieces with `python3 docs/checkpoints/swamp-props/handback/apply.py --ground swamp_base --floors swamp_peat`.
It is safe to run again; without the options it keeps the base piece and floor slots already in the tree. After it:

- Refit the showcase heights in cell (8, 1) of `kit_scene.rs`: they were fitted to `forest_base`.
- Repin `PINNED_LEN` and `PINNED_HASH` of the showcase layout from
  `cargo test -p hex-render --features gate-tools --lib kit_layout_is_the_pinned_vector`. Without the feature the
  test is not compiled and the command passes having run nothing.
- Add `swamp` to the pack list in `CLAUDE.md` (Kit streaming). The code's lists have it.
- `every_prop_piece_is_classified` (hex-play) fails until a tile's scatter rules place all six pieces.
- Remove any second `swamp` pack entry if both branches added one in different forms.

Placing them:

- The steepest ground each piece may stand on, in metres per metre (`slope.py`, which reads `target/kit-stage`):

| piece | limit |
|---|---|
| `dead_tree` | 0.40 |
| `dead_tree_broken` | 0.47 |
| `stump_hollow` | 0.43 |
| `sedge_swamp` | 0.50 (its solid body; the blades may hang) |
| `roots_bare` | 0.35 |
| `log_mossy` | along its length 0.13 (LOD0), 0.11 (LOD1), 0.08 (LOD2, past 400 m) |

- Lay the log's length (+x) along the contour: its ends lift on a gentle slope while its middle stays down.
- `dead_tree` reaches 2.45 m from its centre. Beyond 1.2 m out that is branches alone, and the front right one droops
  to 1.39 m above the ground at its tip. The collider is 0.62 m, so a walker can pass through that tip.
- `sedge_swamp` and `roots_bare` are walked through. They have `grows_through` set, so grass keeps clear of their centres.

## Proposed perch points for `dead_tree` (wired 2026-12-25)

For `canopy_perches` in `crates/hex-play/src/boids/plan.rs`. Runtime frame (x, y up, z), metres from the piece's
origin, on the top surface of the branch in LOD0. The best four below are `DEAD_TREE_PERCHES` there.

| branch | point |
|---|---|
| high right, crest | (0.86, 5.23, -0.66) |
| high right, tip | (1.63, 5.42, -1.01) |
| left, crest | (-1.24, 4.26, 0.14) |
| left, tip | (-1.67, 4.22, 0.09) |
| back, crest | (-0.12, 3.45, -0.73) |
| front right, shoulder | (0.55, 2.95, 0.06) |

Best four: both high right points, the left crest and the back crest. The front right branch's outer end is too low for a
bird beside a walker (1.4 to 1.8 m).
