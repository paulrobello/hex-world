# Desert: evidence

Owner approved 2026-12-24 (DER1, DEQ1 to DEQ5, all O1; `docs/review/2026-12-20-owner-queue.md`). `sheet.jpg` holds the stills (`make shots-desert`), `shrub_motion.py` the shrub flicker.

## Frame time

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`): the desert costs less than Meadow at all three cameras. At 1440p it takes 0.53 ms less from above, 2.68 less at play distance and 2.95 less near the ground, and at 4K 0.48, 2.57 and 3.07 less. The figures below were measured before the timing fix, and the merge was approved on them.

16 desert tiles against the same world with Meadow in their place: MiniMac, High tier, 2560x1440, noon, uncapped frames with no GPU markers, 600 frames a sample, two runs of three rounds (`perf/timing-1.json`, `perf/timing-2.json`, script `timing.mjs`), commit `9a8e7e9`, host load 1.3 to 9.7 (limit 15). p50 in ms.

| Camera | Meadow | Desert |
|---|---|---|
| Group from above | 8.62 to 8.70 in four rounds, 10.65 to 10.67 in two | 10.06 to 10.11 |
| Play distance | 9.56 to 9.65 in four rounds, 11.95 to 11.96 in two | 9.32 to 9.37 |
| Near the ground | 10.60 to 10.76 in four rounds, 13.01 to 13.04 in two | 9.95 to 10.00 |

- From above the desert costs about 1.4 ms more than Meadow's faster rounds; at the other two cameras it costs less.
- Meadow ran about 2 ms slower at every camera in two of its six launches. The cause is not known.
- Not measured: other tiers, night, browser timing, phones.

## Gates

`9a8e7e9` on MiniMac, 2026-12-24: `kit-check`, `thumbs`, `checkall-ci` and `web-smoke` exit 0. Later commits change docs, evidence and approval records only. First load 25,474,682 bytes (+20,843 over `b8a717d`).
