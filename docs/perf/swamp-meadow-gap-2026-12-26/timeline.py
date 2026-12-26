#!/usr/bin/env python3
"""The median frame of a Metal System Trace, encoder by encoder, with each one's start and end.

metal-encoders.py sums durations, which hides how encoders overlap. This cuts the trace into frames at one
encoder label and gives, per (label, channel), the median start and end from the frame's start, the busy time,
and the frame's busy and idle time.
usage: timeline.py <metal-gpu-intervals.xml> <out.json> [--cut <label part>] [--process hex-world]
"""

import json
import sys
from collections import defaultdict
from importlib import import_module
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/perf"))


def main() -> None:
    a = sys.argv[1:]
    cut = a[a.index("--cut") + 1] if "--cut" in a else "early_mesh_preprocessing"
    proc = a[a.index("--process") + 1] if "--process" in a else "hex-world"
    ivs: list[tuple[int, int, str, str]] = []
    for r in import_module("metal-encoders").read_rows(a[0]):
        if proc not in r.get("process", ("", ""))[1]:
            continue
        raw = r.get("event-label", ("", ""))
        s, d = int(r["start"][0]), int(r["duration"][0])
        ivs.append((s, s + d, (raw[1] or raw[0]).split("  (")[0].strip(), r.get("channel-name", ("", ""))[0]))
    ivs.sort()
    starts = [s for s, _, label, _ in ivs if cut in label]
    if len(starts) < 10:
        labels = sorted({i[2] for i in ivs})
        raise SystemExit(f"{len(starts)} frames cut at {cut!r}; labels: {labels}")
    enc: dict[tuple[str, str], list[tuple[float, float, float]]] = defaultdict(list)
    walls, busys = [], []
    for lo, hi in zip(starts[2:-2], starts[3:-1]):
        fr = [i for i in ivs if lo <= i[0] < hi]
        walls.append((hi - lo) / 1e6)
        end, busy = lo, 0
        per: dict[tuple[str, str], list[int]] = {}
        for s, e, label, ch in fr:
            busy += max(0, e - max(s, end))
            end = max(end, e)
            p = per.setdefault((label, ch), [s, e, 0])
            p[1] = max(p[1], e)
            p[2] += e - s
        busys.append(busy / 1e6)
        for k, (s, e, b) in per.items():
            enc[k].append(((s - lo) / 1e6, (e - lo) / 1e6, b / 1e6))
    n = len(walls)
    table = sorted(({"label": k[0], "channel": k[1], "share": round(len(v) / n, 2),
                     **{f: round(median(x[i] for x in v), 3) for i, f in enumerate(("start", "end", "busy"))}}
                    for k, v in enc.items() if len(v) > n / 5), key=lambda t: t["start"])
    res = {"frames": n, "wall_ms": round(median(walls), 3), "busy_ms": round(median(busys), 3), "encoders": table}
    Path(a[1]).write_text(json.dumps(res, indent=1) + "\n")
    print({k: res[k] for k in ("frames", "wall_ms", "busy_ms")})
    for t in table:
        print(f"{t['start']:8.3f} {t['end']:8.3f} {t['busy']:7.3f} {t['share']:5} {t['channel'][:9]:9} {t['label'][:80]}")


if __name__ == "__main__":
    main()
