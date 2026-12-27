# town_house_mirror friction log

1. **The collider is not mirrored.** `hero_variants_fit_inside_the_authored_piece` wants a variant's ground box inside its original's, and town_house's box is 5 cm off centre. The variant takes the original's own box, so its stack stands 5 cm outside it. Skill: proposed note in gates.md, "A mirrored variant keeps its original's collider box".
2. **Mirror the faces, not the object.** Every face is mirrored as it is built (y negated, corner order reversed), before the unwrap and the bake, so nothing has a negative scale. `docs/checkpoints/town-variants/mirror_check.py` proves the winding and the tangent frame on the export.
3. **`generator_deps` follows only `_*.py` imports,** so an edit to town_house.py does not mark this piece stale. Its hash is in the bake report's `layout.base`. Skill: proposed, `lib.export.generator_deps` (and the gate's mirror of it) should also follow a sibling generator without the underscore.
