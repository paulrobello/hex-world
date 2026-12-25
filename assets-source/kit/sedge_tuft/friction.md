# sedge_tuft friction

1. **The straw's meshes could not be reused as they are.** A tundra does not load the desert pack, so the
   straw's atlas is out of reach, and a manifest tint on it would still need that atlas. The straw's
   atlas layout, tone ramp and wind code were reused instead: `_sedge_tuft.py` sets `_straw_tuft`'s module
   globals and draws its own atlas and cards, so the approved straw is neither edited nor stale. No skill
   change (SKILL.md, "Helpers", already says so).
2. **A tuft in the ground's own olive would not show.** The rim's ground is already painted olive, so the
   colours were set by brightness against the game's moss. My first reading of ref-1 (1.5 to 2 times the
   moss) was too high: a recheck over five patches of each gives about 1.3. At 1.4 the rim hardly showed
   from 109 m, so the final tufts are 1.7 to 1.8 times the moss, lighter than ref-1 on purpose.
   Proposed `pitfalls.md` text, Leaves, foliage and LODs: "Set a small plant's colour by its brightness
   against the ground it stands on, measured in an engine still at the play camera over several
   patches, not by the reference's own colour value (sedge_tuft, 2026-12-24)."
3. **A software preview replaced the first Blender rounds.** Generators that build on `_desert.Mesh` and
   numpy atlases run with `bpy`, `bmesh` and `lib` stubbed, so a 100-line rasteriser drew every LOD and a
   rim strip at 49 m and 109 m in 5 s. Two colour and size rounds cost no Blender or GPU time.
4. **A second user of the rim rule would have moved the first one's tufts.** The clump threshold and the
   thinning were constants shared by every family. They are fields of `RimBand` now, and
   `rim_tufts_move_no_other_prop` pins the straw's own layout as well as the other props.
5. **Six look rounds, and each fault showed at only one distance.** Round 1 crossed pale sticks at the
   front of a tuft, because the play camera's downward angle sees a leaning card edge-on.
   Round 3 looked like mushroom caps at eye level. Round 4 was good at eye level and merged into lumps from
   26 m. Round 5 was good up close and hardly showed at 109 m, which a labelled sheet hid and a native-size
   before and after crop showed at once. Proposed `pitfalls.md` text, Leaves, foliage and LODs: "Judge a small card plant at eye level, 26 m,
   49 m and 109 m in every round, at native size beside the same camera's "before". A look tuned at one distance fails at another (sedge_tuft, 2026-12-24)."
6. **Thin blades vanish in the mips.** At 26 m a 512 px atlas on a 0.5 m card is sampled about four levels
   down, at 49 m about five, so 1 to 2 px blades average into a flat lump. The preview hid this until it
   sampled real mips instead of the full texture. Proposed `pitfalls.md` text: "Draw a small plant's blades
   wide enough to survive the mip it is seen at (atlas texels per screen pixel at the play camera), with
   tones that differ from blade to blade, and preview with real mips."
7. **`hexw-turn.sh` is not executable.** Call it with `bash`.
