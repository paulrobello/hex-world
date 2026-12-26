#!/usr/bin/env python3
"""The encoders of three frames of a Metal System Trace in the order the app encodes them, one line a frame.

usage: pass-order.py <prefix>...   each with <prefix>.xml (metal-gpu-intervals) and <prefix>.subs.xml
(metal-application-command-buffer-submissions). Run from the repo root.
"""

import sys
from importlib import import_module
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/perf"))
SLACK_NS = 400_000


def main() -> None:
    read = import_module("metal-encoders").read_rows
    for p in sys.argv[1:]:
        commit = {
            r["cmdbuffer-id"][0]: int(r["start"][0]) + int(r["duration"][0])
            for r in read(f"{p}.subs.xml")
            if "hex-world" in r["process"][1]
        }
        runs = set()
        for r in read(f"{p}.xml"):
            if "hex-world" in r["process"][1] and r["cmdbuffer-id"][0] in commit:
                raw = r["event-label"]
                runs.add(
                    (
                        commit[r["cmdbuffer-id"][0]],
                        int(r["encoder-id"][0]),
                        (raw[1] or raw[0]).split("  (")[0].split(":")[0],
                    )
                )
        cuts = sorted(
            at for at, _, label in runs if label == "early_mesh_preprocessing"
        )
        for f in (20, 40, 60):
            lo, hi = cuts[f] - SLACK_NS, cuts[f + 1] - SLACK_NS
            print(
                f"{Path(p).name} frame {f}:",
                " > ".join(
                    dict.fromkeys(n for at, _, n in sorted(runs) if lo <= at < hi)
                ),
            )


if __name__ == "__main__":
    main()
