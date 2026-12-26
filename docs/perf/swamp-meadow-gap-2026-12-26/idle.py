#!/usr/bin/env python3
"""GPU idle and busy time per frame of each trace, and where in the frame the idle time falls.

usage: idle.py <metal-gpu-intervals.xml>...
Idle is time with none of the app's encoders running. `other` is the part of it in which another process ran.
"""

import sys
from importlib import import_module
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/perf"))


def main() -> None:
    for src in sys.argv[1:]:
        app: list[tuple[int, int, str]] = []
        other: list[tuple[int, int]] = []
        for r in import_module("metal-encoders").read_rows(src):
            s = int(r["start"][0])
            e = s + int(r["duration"][0])
            if "hex-world" in r.get("process", ("", ""))[1]:
                raw = r.get("event-label", ("", ""))
                app.append((s, e, (raw[1] or raw[0]).split("  (")[0].split(":")[0].strip()))
            else:
                other.append((s, e))
        app.sort()
        cuts = [s for s, _, x in app if x == "early_mesh_preprocessing"]
        out = []
        for lo, hi in zip(cuts[3:-3], cuts[4:-2]):
            end, idle, gaps, before_ssao, foreign, ssao = lo, 0, 0, 0, 0, False
            for s, _, x in [*(i for i in app if lo <= i[0] < hi), (hi, hi, "end")]:
                if s > end:
                    idle += s - end
                    gaps += s - end > 20_000
                    before_ssao += 0 if ssao else s - end
                    foreign += sum(max(0, min(s, b) - max(end, a)) for a, b in other)
                ssao = ssao or x == "ssao_preprocess_depth"
                end = max(end, next(e for a, e, y in app if a == s and y == x) if x != "end" else hi)
            out.append(((hi - lo) / 1e6, idle / 1e6, before_ssao / 1e6, foreign / 1e6, gaps))
        m = [median(o[i] for o in out) for i in range(5)]
        print(f"{Path(src).stem:28} frames {len(out):4} wall {m[0]:6.2f} busy {m[0] - m[1]:6.2f} idle {m[1]:5.2f} "
              f"(before SSAO {m[2]:5.2f}, other process {m[3]:4.2f}) gaps over 20 us {m[4]:.0f}")


if __name__ == "__main__":
    main()
