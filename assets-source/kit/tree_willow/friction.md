# tree_willow friction

1. **A hanging crown is the wrong shape for the tree wind.** A tree leans from its base, so its top swings more than the
   tips of its curtains, and the tree gate rejects a swaying vertex below 0.5 m, where these curtains end. The willows are
   props with the plant wind, which bends by U squared: 0 on the trunk, 1 at the tips. That needed a triangle exception
   (`WILLOW_LOD0_MAX`, 3,000), because a prop is held to 1,500.
2. **A leaf strip that looks right flat looked like thick straps in the engine.** The first strip had leaves up to 58 px long
   and 6 px wide, nearly parallel to the twig, and filled 56% of the card. Shorter, thinner leaves (24 to 43 px, up to 5 px
   wide) at 12 to 52 degrees, filling 36%, read as feathers. A side by side of an engine still and the reference showed it;
   the flat atlas did not.
3. **The software preview passed bark that the density gate refused.** The preview draws any UVs, so 196 px/m went
   unnoticed until the bake. Measure texel density in the preview as well.
