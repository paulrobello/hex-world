# Steering a boat (P8)

Owner, 2026-12-28: "P8, i want to be able to use boats / ships also". Design:
`docs/superpowers/specs/2026-12-28-steer-boats-design.md`. `make shots-boat-steer` writes the stills
and state dumps here from `make_shots.py`'s scripts; `check.mjs` reads the dumps back.

`seats.py` (run by hand) compared the seats and showed a white sliver on the sailing boat's floor.
It was the sea. The boats rode waves the sea did not have (its wave directions came from a hash the GPU
rounds differently), and the water's hull clip was an oval narrower than the hull. Both now share one
wave table, and the clip is each hull's measured sections in its drawn heading, pitch and roll
(`HULL_SECTIONS`; `no_sea_shows_on_the_floor`). `floor-before-after.jpg` shows the same trip before and after.
