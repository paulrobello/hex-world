#!/usr/bin/env python3
"""Perf table for the shelter mask: python3 perf_table.py <runs-dir>

Reads `<runs-dir>/perf-<camera>-<base|tip>-<round>/precip-perf.json` (one round per file, base and tip
interleaved by `e2e/perf-precip-native.mjs` runs) and prints, per camera and arm, the mean over
rounds of the High tier's frame total p95 and the transparent p95 for each build with their min..max spread,
plus the largest load seen before or after any sample.
"""

from __future__ import annotations

import json
import pathlib
import re
import sys
from collections import defaultdict


def main(root: pathlib.Path) -> int:
    rows: dict[tuple[str, str, str], list[dict]] = defaultdict(list)
    loads: list[float] = []
    for f in sorted(root.glob("perf-*-*-*/precip-perf.json")):
        m = re.match(r"perf-(\w+)-(base|tip)-(\d+)", f.parent.name)
        if not m:
            continue
        cam, build, _ = m.groups()
        for r in json.loads(f.read_text())["runs"]:
            if r["tier"] != "high":
                continue
            rows[(cam, r["arm"], build)].append(r)
            loads += [r["load_before"], r["load_after"]]

    def stat(rs: list[dict], key: str) -> str:
        xs = [r[key]["p95"] for r in rs if r.get(key)]
        return f"{sum(xs) / len(xs):.2f} ({min(xs):.2f}..{max(xs):.2f})" if xs else "-"

    print("| Camera | Arm | Rounds | Total p95 base (ms) | Total p95 tip (ms) | Transparent p95 base (ms) | Transparent p95 tip (ms) |")
    print("|---|---|---|---|---|---|---|")
    order = ["clear", "rain", "snow", "snow_lying"]
    for cam, arm in sorted({(c, a) for c, a, _ in rows}, key=lambda k: (k[0], order.index(k[1]) if k[1] in order else 9)):
        b, t = rows[(cam, arm, "base")], rows[(cam, arm, "tip")]
        print(f"| {cam} | {arm} | {len(b)}/{len(t)} | {stat(b, 'total')} | {stat(t, 'total')} | {stat(b, 'transparent')} | {stat(t, 'transparent')} |")
    if loads:
        print(f"\nHost 1-minute load before and after every sample: {min(loads):.2f} to {max(loads):.2f}.")
    return 0


if __name__ == "__main__":
    sys.exit(main(pathlib.Path(sys.argv[1])))
