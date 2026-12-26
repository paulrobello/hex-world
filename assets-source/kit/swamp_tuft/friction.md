# swamp_tuft friction

1. **No existing tuft could be tinted.** `straw_tuft` and `sedge_tuft` sit in the desert and tundra packs, which a
   swamp does not load, and a manifest colour belongs to the piece, so a dark tint would change them there too.
   `sedge_swamp` is in the pack but is a low rosette. The tuft is new geometry on `sedge_swamp`'s atlas under a dark
   slot colour, so it adds one small GLB and no texture.
2. **An atlas strip above the fans leaks at coarse mips.** `sedge_swamp`'s cards ran to the top of the fan area, 6 px
   under the opaque strip, so from 26 m each card's top row drew dark dashes over the tips. It was in the approved
   piece as well, hidden because both were dark. Cards now stop a mip-4 texel (16 px) short. Proposed `pitfalls.md`
   text, Leaves, foliage and LODs: "End a card at least one texel of the coarsest mip it is seen at (16 px at mip 4)
   below any opaque strip in the atlas, or the strip draws dashes over the blade tips (sedge_swamp, 2026-12-25)."
3. **A tone measured in the reference is not the tone to paint.** A slot colour set by eye in the software preview
   came out darker in the engine, because the tufts shade each other. The colour was set from engine stills, by the
   ratio of the tufts to the meadow beside them.
