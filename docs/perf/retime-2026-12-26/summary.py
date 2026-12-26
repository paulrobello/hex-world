#!/usr/bin/env python3
"""The tables of this folder's README from its raw files: medians, ranges and per-round (paired) differences.

usage: python3 docs/perf/retime-2026-12-26/summary.py [folder]
"""

from __future__ import annotations

import json
import random
import statistics as st
import sys
from pathlib import Path

HERE = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent
Row = dict[str, object]


def load(pattern: str) -> list[Row]:
    return [r for f in sorted(HERE.glob(pattern)) for r in json.loads(f.read_text())]


def cell(v: list[float], sign: str = "") -> str:
    return (
        f"{st.median(v):{sign}.2f} ({min(v):{sign}.2f} to {max(v):{sign}.2f}, n={len(v)})"
        if v
        else "-"
    )


def pick(rows: list[Row], stat: str, **want: object) -> dict[int, float]:
    out = {}
    for r in rows:
        if all(r[k] == v for k, v in want.items()):
            out[r["round"]] = r["frame_ms"][stat] if "frame_ms" in r else r[stat]
    return out


def diff(a: dict[int, float], b: dict[int, float]) -> list[float]:
    return [a[k] - b[k] for k in sorted(a) if k in b]


def loads(rows: list[Row]) -> str:
    v = [float(r[k]) for r in rows for k in ("load_before", "load_after")]
    return f"load {min(v):.1f} to {max(v):.1f}" if v else "no rows"


for f in (
    "volcano-live-close",
    "volcano-live-tile",
    "volcano-tile",
    "volcano-tile-repeat",
    "volcano-close-repeat",
):
    rows = load(f"{f}.json")
    print(f"\n{f}: {loads(rows)}")
    for arm in dict.fromkeys(r["arm"] for r in rows):
        print(
            f"  {arm:6}",
            *(
                f"{s} {cell(list(pick(rows, s, arm=arm).values()))} over rest "
                f"{cell(diff(pick(rows, s, arm=arm), pick(rows, s, arm='rest')), '+')} |"
                for s in ("p50", "p95")
            ),
        )

rows = load("storm-*.json")
print(f"\nstorm: {loads(rows)}")
for view in dict.fromkeys(r["view"] for r in rows):
    for s in ("mean", "p50", "p95"):
        g = {
            (t, a): pick(rows, s, view=view, tree=t, arm=a)
            for t in ("pin", "nopin")
            for a in ("clear", "storm")
        }
        for t in ("pin", "nopin"):
            m = st.median(g[t, "storm"].values()) - st.median(g[t, "clear"].values())
            print(
                f"  {view:8} {s:4} {t:5} clear {cell(list(g[t, 'clear'].values()))} storm {cell(list(g[t, 'storm'].values()))} "
                f"difference of medians {m:+.2f}, by round {cell(diff(g[t, 'storm'], g[t, 'clear']), '+')}"
            )
        for a in ("clear", "storm"):
            print(
                f"  {view:8} {s:4} no pin less pin, {a}: {cell(diff(g['nopin', a], g['pin', a]), '+')}"
            )

for size in ("2560x1440", "3840x2160"):
    rows = load(f"desert-{size}*.json")
    print(f"\ndesert {size}: {loads(rows)}")
    for view in dict.fromkeys(r["view"] for r in rows):
        for s in ("p50", "p95"):
            d, m = (pick(rows, s, view=view, world=w) for w in ("desert", "meadow"))
            print(
                f"  {view:6} {s} meadow {cell(list(m.values()))} desert {cell(list(d.values()))} desert less meadow {cell(diff(d, m), '+')}"
            )

for kind in ("swamp", "tundra"):
    rows = load(f"parts-{kind}-*.json")
    print(f"\nparts {kind}: {loads(rows)}")
    for arm in dict.fromkeys(r["arm"] for r in rows):
        base = kind if arm.startswith(kind) else "meadow"
        print(
            f"  {arm:20} p50 {cell(list(pick(rows, 'p50', arm=arm).values()))} {base} less this "
            f"{cell(diff(pick(rows, 'p50', arm=base), pick(rows, 'p50', arm=arm)), '+')}"
        )


def resampled(storm: dict[int, float], clear: dict[int, float]) -> tuple[float, float]:
    """The middle 95% of the difference of medians over 20,000 resamplings of the rounds."""
    rng, rounds, out = random.Random(1), sorted(storm), []
    for _ in range(20_000):
        k = rng.choices(rounds, k=len(rounds))
        out.append(st.median(storm[i] for i in k) - st.median(clear[i] for i in k))
    out.sort()
    return out[500], out[19_500]


rows = load("control-*.json")
print(f"\nstorm, GPU idle: {loads(rows)}")
for tree in ("limit", "nolimit"):
    for skip in ((), (0,)):  # round 0 overlapped a backup
        for s in ("p50", "p95"):
            c, w = (
                {
                    k: v
                    for k, v in pick(rows, s, tree=tree, arm=a).items()
                    if k not in skip
                }
                for a in ("clear", "storm")
            )
            d, (lo, hi) = diff(w, c), resampled(w, c)
            print(
                f"  {tree:7} {len(d)} rounds {s} difference of medians {st.median(w.values()) - st.median(c.values()):+.2f}, "
                f"resampled {lo:+.2f} to {hi:+.2f}, by round {cell(d, '+')}, over 0.75: {sum(x > 0.75 for x in d)}"
            )

rows = load("pin-repeat-*.json")
print(f"\npin repeat, GPU idle: {loads(rows)}")
for view in ("river", "horizon"):
    for s in ("mean", "p50", "p95"):
        a, b = (pick(rows, s, view=view, tree=t) for t in ("nopin", "pin"))
        print(f"  {view:8} {s:4} no pin less pin {cell(diff(a, b), '+')}")

for kind in ("swamp", "tundra"):
    rows = load(f"parts-{kind}-*.json")
    g = {a: pick(rows, "p50", arm=a) for a in dict.fromkeys(r["arm"] for r in rows)}
    parts = {
        "overlays": diff(g[kind], g[f"{kind}-no-overlays"]),
        "props": diff(g[kind], g[f"{kind}-no-props"]),
        "bare ground less Meadow's": diff(
            g[f"{kind}-ground-only"], g["meadow-no-props"]
        ),
        "Meadow's own props": diff(g["meadow-no-props"], g["meadow"]),
    }
    if kind == "swamp":
        parts["water"] = diff(g[kind], g["swamp-no-water"])
    gap = diff(g[kind], g["meadow"])
    print(f"\nsplit {kind}: world less Meadow {cell(gap, '+')}")
    for name, v in parts.items():
        print(f"  {name:26} {cell(v, '+')}")
    print(
        f"  {'not added up':26} {cell([x - sum(p) for x, p in zip(gap, zip(*parts.values()))], '+')}"
    )
