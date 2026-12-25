# straw_tuft friction

1. **The runtime blades could not do this job.** They are gone 58 m from the camera and the group view
   stands 109 m away. Reading `grass.rs` settled it without a still. No skill change.
2. **An opaque core inside open fans read as a smooth lump, then a ring of outward cards read as a bowl.**
   From the play camera one looks down into a tuft, so the middle needs its own near-upright fans, over a
   core lower than half the tuft's height. Two rebuilds, 10 min. Proposed `pitfalls.md` text, Leaves,
   foliage and LODs: "The play camera looks down into a low tuft: give it two or three near-upright cards
   through the middle, or the outward ring reads as a bowl. Judge the still from about 40 degrees up."
3. **A dense foot in the card keeps a thin-bladed plant steady.** The fan tile is solid under a ragged
   dome with blades over it, so coverage holds at 0.46 to 0.50 down the mips. Proposed `pitfalls.md` text,
   same section: "Paint a solid ragged foot under thin blades. With an opaque core in every LOD, not only
   LOD1 and LOD2, it cut flicker at 60 m to about half the dry shrubs' or less (straw_tuft, 2026-12-24)."
4. **An evergreen foliage slot ignores the masks' R in winter.** `kit_material.wesl` dusts it as needles, by
   the normal alone, so a snow gradient painted in the masks shows only under `--kit_hooks snow`.
   Proposed `pitfalls.md` text, same section: "The lying snow on an EVERGREEN_PIECES slot is the needle
   dusting: it follows the normal and a fixed cap, never the masks' R."
5. **Local builds stopped with exit 145.** The load gate on macdaddy pauses cargo above load 100
   (`~/.claude/guides/infrastructure.md`). Running cargo under a parent that waits for the real exit got
   through it. No skill change.
6. **Two gate runs failed on pins that a new piece always moves.** A row added to
   `scripts/shots/targets.json` needs the table in `docs/agent-operability.md` regenerated
   (`python3 scripts/shots/targets.py --markdown`), which `make shots-test` checks. A showcase row in
   `kit_scene.rs` changes `PINNED_LEN` and `PINNED_HASH` in the same file. `cargo test -p hex-render --lib`
   passed without that second test, which only the workspace build compiles. Cost about 25 min of queue.
   Proposed `gates.md` text: "Before booking the full gate, run `make shots-test` and
   `cargo test --workspace`. `cargo test -p hex-render` alone skips the showcase layout pin."
