# Steering the ship (P8, phase 2)

Owner, 2026-12-28: "P8, i want to be able to use boats / ships also". Design and the choices not taken:
`docs/superpowers/specs/2026-12-28-steer-boats-design.md`. `make shots-ship-steer` writes the stills and
state dumps here from `make_shots.py`'s scripts; `check.mjs` reads the dumps back. Not reviewed by the
owner yet.

`bay.hexworld` is written by `BAY_WRITE=1 cargo test -p hex-play --lib the_bay_checkpoint_is_current`
from `bay_world` (`crates/hex-play/src/boats/tests.rs`), which also checks it is current. The `ship-wash-*`
and `ship-screw` stills fly the photo camera to where she is when `ship-photo` is taken: if her handling or
the trip changes, `UNDER_WAY` and `HEADING` in `make_shots.py` must follow.
`ship-hint-*` and `ship-night-web` are from the browser: `node e2e/ship-steer.mjs dist docs/checkpoints/ship-steer`.
