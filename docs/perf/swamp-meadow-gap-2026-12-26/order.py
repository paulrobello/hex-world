#!/usr/bin/env python3
"""How long commands wait between commit and the GPU, and whether two traces commit the same encoders in the same order.

Matches GPU intervals to commits by command buffer id. The order is that of one frame per trace, the 41st.
usage: order.py <prefix> <prefix>   each with <prefix>.xml (metal-gpu-intervals) and
<prefix>.metal-application-command-buffer-submissions.xml
"""

import sys
from importlib import import_module
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/perf"))
SLACK_NS = 400_000


def main() -> None:
    read = import_module("metal-encoders").read_rows
    orders: list[list[str]] = []
    for p in sys.argv[1:3]:
        subs = read(f"{p}.metal-application-command-buffer-submissions.xml")
        commit = {r["cmdbuffer-id"][0]: int(r["start"][0]) + int(r["duration"][0])
                  for r in subs if "hex-world" in r["process"][1]}
        runs = []
        for r in read(f"{p}.xml"):
            if "hex-world" in r["process"][1] and r["cmdbuffer-id"][0] in commit:
                raw = r["event-label"]
                runs.append((commit[r["cmdbuffer-id"][0]], int(r["encoder-id"][0]), int(r["start"][0]),
                             (raw[1] or raw[0]).split("  (")[0].split(":")[0]))
        waits = [(start - at) / 1e6 for at, _, start, _ in runs]
        cuts = sorted(at for at, _, _, label in runs if label == "early_mesh_preprocessing")
        lo, hi = cuts[40] - SLACK_NS, cuts[41] - SLACK_NS
        orders.append(list(dict.fromkeys(label for at, _, _, label in sorted(runs) if lo <= at < hi)))
        print(f"{Path(p).name}: commit to GPU start {min(waits):.0f} to {max(waits):.0f} ms, median {median(waits):.0f}; "
              f"{len(orders[-1])} encoder labels in the frame")
    print("same encoder order:", orders[0] == orders[1])


if __name__ == "__main__":
    main()
