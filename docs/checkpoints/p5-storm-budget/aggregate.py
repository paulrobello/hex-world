#!/usr/bin/env python3
"""Median per (variant, arm) of the `transparent` p95 and total p95 from `perf/variants.json`
(variants.mjs), the delta over the same variant's clear arm (`main`'s clear for variants that have
no clear arm) and the load range. Prints a markdown table. Usage: python3 aggregate.py [file]"""

from __future__ import annotations

import json
import pathlib
import statistics
import sys
from collections import defaultdict

HERE = pathlib.Path(__file__).resolve().parent
rows = json.loads(pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else HERE / "perf/variants.json").read_text())
by: dict[tuple[str, str], list[dict]] = defaultdict(list)
for r in rows:
    by[(r["variant"], r["arm"])].append(r)


def med(v: str, a: str, key: str) -> float | None:
    xs = [r[key]["p95"] if key != "transparent" else r["transparent"]["p95"] for r in by.get((v, a), [])]
    return round(statistics.median(xs), 2) if xs else None


clear = med("main", "clear", "transparent")
print(f"clear (main) transparent p95 median {clear}")
print("| variant | arm | n | transparent p95 per round | median | delta over clear | total p95 median | load max (before/after) |")
print("|---|---|---|---|---|---|---|---|")
for (v, a), rs in sorted(by.items(), key=lambda kv: (kv[0][0] != "main", kv[0][0], kv[0][1])):
    tr = [r["transparent"]["p95"] for r in rs]
    own_clear = med(v, "clear", "transparent") if (v, "clear") in by else clear
    m = round(statistics.median(tr), 2)
    lb = max(r["load_before"] for r in rs)
    la = max(r["load_after"] for r in rs)
    print(f"| {v} | {a} | {len(rs)} | {' '.join(f'{x:.2f}' for x in tr)} | {m} | {m - own_clear:+.2f} | "
          f"{med(v, a, 'total')} | {lb:.1f} / {la:.1f} |")
