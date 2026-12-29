# Close-up check (P8)

Kit pieces and ground seen from a walker's eye (1.7 m), 2026-12-28. Owner answers: `docs/review/2026-12-20-owner-queue.md` (CUR1, CUQ1 to CUQ7, all O1). `review/` holds the pictures of each finding, worst first; `banks-before-after.jpg` the texture fix on slopes (`tile_frame` in `crates/hex-render/src/kit_common.wesl`).

`make_shots.py` (showcase pieces), `make_play.py` (tiles in a world), `make_banks.py` (the same river near and far from the map's centre) and `make_rest.py` (trains, cars, small pieces) write the scripts beside them; run one by hand with `--script`. The showcase positions come from the test `the_layout_can_be_exported` (`KIT_LAYOUT=<file>`, feature `gate-tools`).

`make_living.py` covers people, birds, fish and tunnel mouths. People and tunnel mouths need nothing. Birds and fish were lit with the prepass normal and ambient occlusion of what lay behind them on High (`BEHIND` in `crates/hex-play/src/boids.rs`; `review/birds-solid.jpg`, `fish-lit.jpg`). The three birds were then reworked (`docs/checkpoints/birds-close/`). `make_sea.py` covers the mackerel, 2026-12-29: from a boat's eye and about a metre over the water they need nothing (`review/mackerel.jpg`).
