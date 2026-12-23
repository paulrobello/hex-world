#!/usr/bin/env python3
"""The marker-free frame time from `timing.mjs` run with GPU_TIMING=off, as markdown tables of medians
over the rounds: each tree's mean, p50 and p95 frame time per view and weather, then each tree's storm
over its own clear sky, with the range of the per-round differences. Usage: python3 frame.py <frame.json>"""

from __future__ import annotations

import json
import pathlib
import statistics as st
import sys

rows = json.loads(pathlib.Path(sys.argv[1]).read_text())
STATS = ("mean", "p50", "p95")


def runs(view: str, arm: str, tree: str, stat: str) -> list[float]:
    picked = [r for r in rows if (r["view"], r["arm"], r["tree"]) == (view, arm, tree)]
    return [r["frame_ms"][stat] for r in sorted(picked, key=lambda r: r["round"])]


def uniq(key: str) -> list[str]:
    return list(dict.fromkeys(r[key] for r in rows))


print("| Camera | Weather | Tree | mean | p50 | p95 |\n|---|---|---|---|---|---|")
for view in uniq("view"):
    for arm in uniq("arm"):
        for tree in uniq("tree"):
            cells = [f"{st.median(runs(view, arm, tree, s)):.2f}" for s in STATS]
            print(f"| {view} | {arm} | {tree} | " + " | ".join(cells) + " |")
print("\n| Camera | Storm over clear | mean | p50 | p95 |\n|---|---|---|---|---|")
for view in uniq("view"):
    for tree in uniq("tree"):
        cells = []
        for s in STATS:
            storm, clear = runs(view, "storm", tree, s), runs(view, "clear", tree, s)
            d = [a - b for a, b in zip(storm, clear)]
            m = st.median(storm) - st.median(clear)
            cells.append(f"{m:+.2f} ({min(d):+.2f} to {max(d):+.2f})")
        print(f"| {view} | {tree} | " + " | ".join(cells) + " |")
loads = [r[k] for r in rows for k in ("load_before", "load_after")]
print(f"\n{len(rows)} samples, load {min(loads):.1f} to {max(loads):.1f}")
