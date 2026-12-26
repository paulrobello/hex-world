# sedge_swamp friction

1. **Fans that only arch outward left a flat rosette with a stub in the middle.** The near-upright cards need
   to arch as well, over a body no taller than half the tussock. Judged from 26 m and 50 m with real mips from
   the first round, so the "good up close, a lump at distance" fault of the other tufts never came up.
2. **`h` is not the height.** Blades arch over, so a tussock built with h 0.68 stood 0.58 m tall. Read the
   built `z` from the kit-build print, not the parameter.
3. **A foliage slot is orange in autumn until its piece is listed.** `sedge_swamp` needs its rows in
   `STRAW_PIECES` and `EVERGREEN_PIECES` (`crates/hex-render/src/hooks.rs`); `handback/apply.py` adds them.
   Proposed `dispatch.md` text, part 11 (Integration): "a grass or sedge needs its season list rows in
   `hooks.rs`, or autumn turns it orange (sedge_swamp, 2026-12-24)."
4. **Paler leaf (SWQ6 O1, 2026-12-25).** Only the atlas tones and the cards' top edge changed. All three review
   distances (26, 50 and 110 m) draw LOD0, so a LOD cannot separate them. The roots stay dark, which keeps the
   tussock's contrast at 26 m while the mean colour rises at 110 m.
