# desert_desert_edge friction log (with its _t00, _t01 and _t10 variants)

1. **COLOR_0 over 1.** The slot colour multiplies COLOR_0, which must stay within 0 to 1, so the slot's
   manifest colour has to be the brightest the blend ever needs. The straw at the sand's foot is far
   brighter than the grass set's mean, which put the first tint over the limit. Fix: `EDGE_TINT` is the
   largest ratio of any colour in the field to the set's mean, with headroom. Lost: 5 min.
2. **One variant set for all six edges.** Forest needs one overlay per edge because its floor has relief
   under the rim. Keeping the desert's outer 4 m level lets one overlay fit every edge, so the variants
   go to open corners instead: 4 pieces, not 24.
