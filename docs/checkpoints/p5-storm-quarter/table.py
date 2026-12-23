#!/usr/bin/env python3
"""The storm's cost over clear from `perf/timing.json` (timing.mjs), as markdown tables: per view, tree and
weather the median over the rounds of `opaque` + `transparent` and of the whole-frame total, p50 and
p95, each less the same tree's clear median, with the range of the per-round deltas in brackets.
Usage: python3 table.py [timing.json]"""

from __future__ import annotations

import json
import pathlib
import statistics as st
import sys

HERE = pathlib.Path(__file__).resolve().parent
rows = json.loads(
    pathlib.Path(
        sys.argv[1] if len(sys.argv) > 1 else HERE / "perf/timing.json"
    ).read_text()
)


def value(r: dict, what: str, stat: str) -> float:
    if what == "total":
        return r["total"][stat]
    return sum(r["passes"][p][stat] for p in what.split("+"))


def pick(view: str, tree: str, arm: str) -> dict[int, dict]:
    return {
        r["round"]: r
        for r in rows
        if (r["view"], r["tree"], r["arm"]) == (view, tree, arm)
    }


def cell(view: str, tree: str, arm: str, what: str, stat: str) -> str:
    a, c = pick(view, tree, arm), pick(view, tree, "clear")
    d = [
        value(a[k], what, stat) - value(c[k], what, stat)
        for k in sorted(a.keys() & c.keys())
    ]
    m = st.median(value(r, what, stat) for r in a.values()) - st.median(
        value(r, what, stat) for r in c.values()
    )
    return f"{m:+.2f} ({min(d):+.2f} to {max(d):+.2f})"


def uniq(key: str) -> list[str]:
    return list(dict.fromkeys(r[key] for r in rows))


COLS = [(w, s) for w in ("opaque+transparent", "total") for s in ("p50", "p95")]
for view in uniq("view"):
    print(f"\n{view} camera, ms over the same tree's clear\n")
    print("| Tree | Weather | " + " | ".join(f"{w} {s}" for w, s in COLS) + " |")
    print("|---|---|" + "---|" * len(COLS))
    for arm in uniq("arm"):
        for tree in uniq("tree"):
            if not pick(view, tree, arm):
                continue
            if arm == "clear":
                cells = [
                    f"{st.median(value(r, w, s) for r in pick(view, tree, arm).values()):.2f}"
                    for w, s in COLS
                ]
            else:
                cells = [cell(view, tree, arm, w, s) for w, s in COLS]
            print(
                f"| {tree} | {arm}{' (absolute)' if arm == 'clear' else ''} | "
                + " | ".join(cells)
                + " |"
            )
loads = [r[k] for r in rows for k in ("load_before", "load_after")]
print(
    f"\n{len(rows)} samples, load {min(loads):.1f} to {max(loads):.1f}, "
    f"{sum(r['discarded'] for r in rows)} discarded, trusted {sorted({str(r['trusted']) for r in rows})}"
)
