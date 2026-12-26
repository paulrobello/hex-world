# Dead wood family friction (dead_tree, dead_tree_broken, stump_hollow, log_mossy, roots_bare)

1. **A tall trunk is longer than its atlas.** 6 m at 260 px/m is 1,560 px and a shared 1024 px atlas cannot
   repeat (unique slots clamp). The trunk runs up the bare-wood rows and back down them, so its height folds at
   the strip's ends and no height shows a seam. Proposed `pitfalls.md` text, new "Trunks": "Fold a long
   trunk's V back along the same grain rows (up, then down) when it outgrows its atlas: grain mirrors without a
   visible seam, a jump back to the first row does not (dead_tree, 2026-12-24)."
2. **Roots stuck on as tubes read as a collar.** The trunk is one skin whose columns gather on the root crests,
   so each root flows out of it, and the moss sits in the gullies because the atlas's tongues are at the same
   fifths of the width as the roots.
3. **A strip's neighbour bleeds into far mips.** The log's mossy ridge first lay beside the branch strip, and a
   grey line ran along the ridge from 50 m. The atlas now puts the ridge beside the moss patch. Proposed
   `pitfalls.md` text, same section: "Order an atlas's strips so neighbours match in colour: at 50 m the mip
   mixes them whatever the gutter (log_mossy, 2026-12-24)."
4. **The CPU preview was calibrated against approved engine shots.** `boulder_frost_large` was drawn from the
   cameras of its own review shots and the exposure and sky light were fitted to them (sun side within 5%), so
   colour rounds needed no GPU turn. Proposed `stages.md` text, after Build: "Preview a numpy-atlas piece on the
   CPU with real mips, and fit the preview's light to an approved piece's engine shot first."
5. **The preview's density differs from the gate's.** It read the median per triangle over all faces; Blender's
   per-polygon figure came out 5 to 20% lower on two pieces and stopped their first builds. No skill change.
6. **A trunk's shaded side drew as dark as the stones' (15 of 255 against the boulder's 13).** A wall turned
   from the sun gets sky light only. Leaning the authored normals toward the sky helps, but past N.y 0.55
   winter's snow lies on the trunk, so the trunk's atlas rows carry a low snow mask. Proposed `pitfalls.md`
   text, "Trunks": "Lean a trunk's normals toward the sky to lift its shaded side, and lower the masks' snow on
   its rows, or winter whitens it (dead_tree, 2026-12-24)."
7. **A borrowed atlas can still be tinted per piece.** The stump's slot has a manifest `color` over the shared
   maps. It multiplies the moss too, so it has to stay mild.
8. **`GIT_LFS_SKIP_SMUDGE=1` must also cover the checkout of the bundle**, not only the clone: the checkout
   failed on a review image that is not on the server yet, and left the tree half switched.
9. **The layout pin test needs `--features gate-tools`.** Run alone with `cargo test -p hex-render`, a name filter
   compiled no showcase module, matched one unrelated test and passed. Proposed `gates.md` text: "Take the new
   layout pin with `cargo test -p hex-render --features gate-tools --lib kit_layout_is_the_pinned_vector`, and
   read that exactly that test ran (dead_tree, 2026-12-25)."
10. **A first provenance run cannot pass `provenance_notes_cite_only_committed_files`.** The approval notes cite the
   sheet and renders, which exist only after the run. Commit them, then run `make kit-check` again.
