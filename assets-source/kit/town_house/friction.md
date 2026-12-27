# town_house friction log

1. **Front gables flush with the front wall leave no room for a main eave.** A main roof with the usual overhang cuts a band across both gables. Fix: the main front slope starts 0.1 m behind the gable walls and each gable slope ends on its plane (`main_x`). Skill: proposed pitfall, "Gables flush with the front wall: start the main slope behind them, with no eave of its own".
2. **`_factory.Mesh`, not `_house.Mesh`.** It builds boxes face by face in a fixed order, and `_house.Wall` works with it because both offer `face(pts, slot, expect)`. Determinism passed first time.
3. **`lod2Drops` is not written by `_house_longhouse.build_piece`,** so a new house driven through it fails the gate. The stage in `_town_buildings.build_piece` follows `factory_works`. Skill: proposed note in stages.md, "New buildings follow factory_works' stage or _town_buildings.build_piece".
4. **The family plinth (0.32 m) shows only 12 cm above a 0.20 m threshold,** where the reference has about three brick courses. Town pieces use 0.48 m.
5. **The contract leaves 5 cm bare.** The threshold may reach x 0.35 and the pavement's back edge is at 0.40 in the piece's frame. See the report.
