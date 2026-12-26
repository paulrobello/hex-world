"""Water that must not change: the PNG frames of water-check.json from two runs of main and two of this branch.
Prints, per view, the largest channel difference (of 255) and the pixels over 2, for main against main and for the
closest pair of main and branch, and writes water-check-measured.json. The swamp tile behind the crater pool, whose
tufts and sedge did change, is cut off the top of those views (SKIP rows). From the repo root:
python3 docs/checkpoints/swamp-rim/water_check.py <main 1> <main 2> <branch 1> <branch 2>  (directories of PNGs)"""
import json
import pathlib
import sys

import numpy as np
from PIL import Image

m1, m2, b1, b2 = (pathlib.Path(p) for p in sys.argv[1:5])
SKIP = {"crater-pool": 260, "crater-close": 95}


def diff(a, b):
    top = next((n for k, n in SKIP.items() if a.stem.endswith(k)), 0)
    x, y = (np.asarray(Image.open(p).convert("RGB"), np.int16)[top:] for p in (a, b))
    d = np.abs(x - y).max(-1)
    return int(d.max()), int((d > 2).sum())


rows = {}
for f in sorted(m1.glob("water-*.png")):
    if f.stem.endswith("swamp-pool"):
        continue  # the look that was meant to change: judged from the stills
    pairs = [diff(m / f.name, b / f.name) for m in (m1, m2) for b in (b1, b2)]
    rows[f.stem] = {"main_main": diff(f, m2 / f.name), "main_branch": min(pairs, key=lambda p: (p[1], p[0]))}
    print(f"{f.stem:30} main/main {rows[f.stem]['main_main']}  main/branch {rows[f.stem]['main_branch']}")
pathlib.Path(__file__).with_name("water-check-measured.json").write_text(json.dumps(rows, indent=1) + "\n")
