# town_shop_cream friction log

1. **A cream front needs a tenth slot.** town_shop already has nine. The render slot replaced `cream`, so the fascia board is render too and the sashes take the shopfront's paint.
2. **The plaster set darkens a tint by a third.** `(1.0, 0.91, 0.7)` read as tan in the engine. A tint above 1 (the soil skirts use 2.5) gives a painted cream.
3. **A no-bake build on one host overwrote a baked report on another.** rsync copied this Mac's `bake-report.json` over the MiniMac's. Fix: take the reports from `target/kit-stage/<id>/`, and leave the piece's folders out of later syncs. Skill: proposed for dispatch.md item 7.
