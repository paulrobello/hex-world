# Seasons that ease in and can change on their own

Owner, 2026-12-28: "also add auto season change option". MiniMac (Apple M6), High, noon.

- `year.mp4` and `river.mp4`: a whole year at four times the speed, each change easing over 12 s of game time.
- `measure.py` on those frames, mean change of a pixel (of 255) between frames 8 apart: a change at once steps by 68.2, the eased one by at most 2.8 (0.9 in the river world). The largest single block left is a moving car.
- `hitch.mjs`, the 2,066-tile world capped at 60 fps, 600 frames round each change: worst frame 19.3 to 31.0 ms eased and 28.9 to 31.8 ms at once, against 19.8 to 30.8 ms with no change. No change creates a pipeline.
- Not measured: the browser, the lower tiers, night.

Owner approved for merge 2026-12-28 (SAR1, SAQ1, SAQ2, all O1), review page https://artifacts.pardev.net/a/01a2be062395730b99cd7bbec28776c6.
