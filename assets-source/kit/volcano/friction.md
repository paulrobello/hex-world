# volcano friction

- 2026-12-24: `cargo test -p hex-render` passes without compiling `kit_scene`, which sits behind the
  `gate-tools` feature: 220 tests run instead of 262 and `kit_layout_is_the_pinned_vector` is silently
  absent. A layout change needs `--features gate-tools` (or the workspace run, where hex-app turns it on).
- 2026-12-24: `make shots-test` and `make ui-check` both need Pillow in the `python3` on PATH. Without it
  they fail as an import error and as three `scripts/shots/run.test.mjs` assertions.
- 2026-12-24: a part that must hug the body by a few centimetres cannot be offset from the high poly or
  from the analytic surface: each LOD's triangles cut the curve by up to 0.5 m. The rock LODs carry the lava
  strip's own faces as fixed triangulation, and each lava vertex moves by the mitre of those faces.
- 2026-12-24: greedy point insertion has to test candidates against the strip's real polygons, not its
  smooth outline: at LOD2 a chord leaves the outline by over a metre, and a rock point landed inside a lava
  triangle (0.54 m of clearance error).
- 2026-12-24: the buried rim of a landform needs a floor on its depth. A tongue's plunging skirt put LOD2
  vertices 7.2 m down, past the tile's skirt bottom at -4, and outside the footprint.
- 2026-12-24: an arc-length flow coordinate measured on the fine surface runs up to 1.5 times its mean rate
  on LOD0's rows, because the lumps between rows are not in the mesh. It is measured over LOD0's rows.
- 2026-12-24: LOD ratios are tight with a runtime part: the part counts in every LOD, and LOD2's fixed ring
  and skirt are 862 of its 1,629 tris.
- 2026-12-24: `git clone -b <branch>` fails on a bundle made from HEAD alone (it holds no branch ref).
  Clone with `--no-checkout`, then `git checkout -B <branch> <sha>`.
- 2026-12-24: no gate and no in-engine shot showed the LOD2 mesh. Rendering `review_render.py` at LOD 1 and 2
  showed a rock slab bridging a tongue's edge, 0.65 m over bare grass (19.6 m2 of stray rock). The error
  samples covered only the exposed rock; they now cover the grass round the foot too, and the generator asserts it.
