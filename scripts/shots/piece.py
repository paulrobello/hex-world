"""Owner-checkpoint shot runner behind `make shots-piece` (docs/agent-operability.md, Make targets).

Runs `target/release/hex-world --script <json>` under `caffeinate -d -u` (an idle display draws
black frames) with `--size 1600x1000 --seed 1 --fps off --tilt off` and any extra flags, never
waiting on host load: shots are not timing measurements. The frames it expects are the script's
`screenshot` and `photo_export` names; each is deleted from `target/shots/` first, so a stale frame
never passes. A shader that does not compile is a failure too. A frame that is missing, empty, unreadable or black (mean below 0.02 of full scale; a
black 1600x1000 frame is about 26 KB with mean 0), a non-zero exit or a timeout re-runs the whole
script once. If the retry still fails it exits 1 and leaves `<out>` untouched.

On success it writes `<out>/<name>.jpg` (JPEG quality 85) for every frame, copies the script's
`dump_state` JSON files, and writes `<out>/<script stem>-shots.json`: the command, each attempt's
1/5/15-minute host load before and after, its exit code and every frame's mean, mean luma and
local contrast (`frame_contrast`, the haze signal a row's check compares against its noon frame).

`--measure <image>...` prints the same per-frame record for existing images as a one-attempt
`-shots.json` document, so a check can be run on committed stills (they are JPEGs).

Usage: python3 scripts/shots/piece.py --script <json> --out <dir> [--bin <path>] [--size WxH]
       [--timeout <s>] [-- <extra hex-world flags>]
       python3 scripts/shots/piece.py --measure <image>...
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

from PIL import Image, ImageStat

BLACK_MEAN = 0.02
# Local contrast: luma blocks of CONTRAST_BLOCK px; a block within VOID_TOLERANCE of the clear colour
# on every channel and flat (luma std at most VOID_FLAT of 255) is the void around the island.
CONTRAST_BLOCK = 16
VOID_RGB = (14, 15, 17)
VOID_TOLERANCE = 4
VOID_FLAT = 3.0
SHOTS = pathlib.Path("target/shots")
# What bevy logs when a pipeline's shader fails: the app runs on without it and exits 0.
SHADER_ERROR = "failed to process shader"
BASE_FLAGS = ["--seed", "1", "--fps", "off", "--tilt", "off"]


def frame_mean(path: pathlib.Path) -> float:
    """Mean of the RGB channels as a share of full scale (0 black, 1 white)."""
    with Image.open(path) as im:
        stat = ImageStat.Stat(im.convert("RGB"))
    return sum(stat.mean) / 3 / 255


def frame_luma(path: pathlib.Path) -> float:
    """Mean luma (Pillow's ITU-R 601 `L` conversion) as a share of full scale."""
    with Image.open(path) as im:
        return ImageStat.Stat(im.convert("L")).mean[0] / 255


def frame_contrast(path: pathlib.Path) -> float:
    """Mean relative local contrast: each CONTRAST_BLOCK square's luma standard deviation over its
    mean luma, averaged over the blocks that are not the void (`VOID_RGB`). Exposure scales a
    block's deviation and mean alike, so a dimmer frame keeps its value, while haze (a colour mixed
    over everything) lifts the mean and flattens the deviation. 0 for a frame that is all void."""
    with Image.open(path) as im:
        rgb = im.convert("RGB")
    luma = rgb.convert("L")
    w, h = rgb.size
    b = CONTRAST_BLOCK
    total, n = 0.0, 0
    for y in range(0, h - b + 1, b):
        for x in range(0, w - b + 1, b):
            box = (x, y, x + b, y + b)
            s = ImageStat.Stat(luma.crop(box))
            mean, std = s.mean[0], s.stddev[0]
            colour = ImageStat.Stat(rgb.crop(box)).mean
            if std <= VOID_FLAT and all(abs(c - v) <= VOID_TOLERANCE for c, v in zip(colour, VOID_RGB)):
                continue
            total += std / max(mean, 1.0)
            n += 1
    return total / n if n else 0.0


def frame_record(path: pathlib.Path) -> dict:
    """A frame's entry in a -shots.json attempt: mean, luma, contrast and problem."""
    problem, mean = frame_problem(path)
    if mean is None:
        return {"mean": None, "luma": None, "contrast": None, "problem": problem}
    return {
        "mean": round(mean, 4),
        "luma": round(frame_luma(path), 4),
        "contrast": round(frame_contrast(path), 4),
        "problem": problem,
    }


def frame_problem(path: pathlib.Path) -> tuple[str | None, float | None]:
    """(problem, mean): problem is None for a usable frame."""
    if not path.exists():
        return "missing", None
    if path.stat().st_size == 0:
        return "empty", None
    try:
        mean = frame_mean(path)
    except (OSError, ValueError) as e:
        return f"unreadable ({e})", None
    if mean < BLACK_MEAN:
        return f"black (mean {mean:.4f})", mean
    return None, mean


def script_outputs(script: pathlib.Path) -> tuple[list[str], list[str]]:
    """(frames, dumps): the PNG names (`screenshot`, `photo_export`) and `dump_state` names."""
    frames: list[str] = []
    dumps: list[str] = []
    for c in json.loads(script.read_text()):
        if c.get("cmd") in ("screenshot", "photo_export"):
            frames.append(c["name"])
        elif c.get("cmd") == "dump_state":
            dumps.append(c["name"])
    return frames, dumps


def ends_with_exit(script: pathlib.Path) -> bool:
    """Whether the script's last command is `exit`: without it the app hands the window back
    and never exits, so every attempt runs to the timeout."""
    cmds = json.loads(script.read_text())
    return bool(cmds) and cmds[-1].get("cmd") == "exit"


def load() -> list[float]:
    return [round(x, 2) for x in os.getloadavg()]


def attempt(
    cmd: list[str], frames: list[str], dumps: list[str], shots: pathlib.Path, timeout: float, log: pathlib.Path
) -> dict:
    """Run the capture once and check every expected frame."""
    shots.mkdir(parents=True, exist_ok=True)
    for n in frames:
        (shots / f"{n}.png").unlink(missing_ok=True)
    for n in dumps:
        (shots / f"{n}.json").unlink(missing_ok=True)
    rec: dict = {"load_before": load()}
    start = time.monotonic()
    with log.open("w") as out:
        try:
            rec["exit"] = subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT, timeout=timeout).returncode
            rec["timed_out"] = False
        except subprocess.TimeoutExpired:
            rec["exit"] = None
            rec["timed_out"] = True
    rec["seconds"] = round(time.monotonic() - start, 1)
    rec["load_after"] = load()
    rec["frames"] = {}
    for n in frames:
        rec["frames"][n] = frame_record(shots / f"{n}.png")
    bad = [f"{n}: {f['problem']}" for n, f in rec["frames"].items() if f["problem"]]
    if not frames:
        bad.append("the script takes no screenshot")
    if rec["timed_out"]:
        bad.append(f"timed out after {timeout:g} s")
    elif rec["exit"] != 0:
        bad.append(f"exit {rec['exit']}")
    if SHADER_ERROR in log.read_text(errors="replace"):
        bad.append("a shader did not compile, so what it draws is missing from the frames")
    rec["problems"] = bad
    return rec


def shoot(
    cmd: list[str], frames: list[str], dumps: list[str], shots: pathlib.Path, timeout: float, log: pathlib.Path
) -> list[dict]:
    """Attempt the capture, and once more if the first attempt failed."""
    tries = [attempt(cmd, frames, dumps, shots, timeout, log)]
    if tries[0]["problems"]:
        print("retrying once: " + "; ".join(tries[0]["problems"]), file=sys.stderr)
        tries.append(attempt(cmd, frames, dumps, shots, timeout, log))
    return tries


def publish(frames: list[str], dumps: list[str], shots: pathlib.Path, out: pathlib.Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    for n in frames:
        with Image.open(shots / f"{n}.png") as im:
            im.convert("RGB").save(out / f"{n}.jpg", "JPEG", quality=85)
    for n in dumps:
        src = shots / f"{n}.json"
        if src.exists():
            shutil.copyfile(src, out / f"{n}.json")


def measure(paths: list[str]) -> dict:
    """A one-attempt -shots.json document for existing images, keyed by file stem."""
    return {"attempts": [{"frames": {pathlib.Path(p).stem: frame_record(pathlib.Path(p)) for p in paths}}]}


def main(argv: list[str]) -> int:
    if argv[:1] == ["--measure"]:
        print(json.dumps(measure(argv[1:]), indent=2))
        return 0
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--script", required=True, type=pathlib.Path)
    ap.add_argument("--out", required=True, type=pathlib.Path)
    ap.add_argument("--bin", default="target/release/hex-world")
    ap.add_argument("--size", default="1600x1000")
    ap.add_argument("--timeout", type=float, default=900)
    ap.add_argument("extra", nargs="*", help="hex-world flags after --, e.g. -- --scenario play")
    a = ap.parse_args(argv)
    if not ends_with_exit(a.script):
        print(f"{a.script}: the last command must be {{\"cmd\": \"exit\"}}, or the run waits out its "
              f"{a.timeout:.0f} s timeout twice", file=sys.stderr)
        return 2
    frames, dumps = script_outputs(a.script)
    app = [a.bin, "--script", str(a.script), "--size", a.size, *BASE_FLAGS, *a.extra]
    log = SHOTS / f"{a.script.stem}-shots.log"
    tries = shoot(["caffeinate", "-d", "-u", *app], frames, dumps, SHOTS, a.timeout, log)
    for t in tries:
        for n, f in t["frames"].items():
            print(f"{n}: {f['problem'] or 'mean %.3f' % f['mean']}")
        print(f"load {t['load_before'][0]} -> {t['load_after'][0]}, {t['seconds']} s, exit {t['exit']}")
    if tries[-1]["problems"]:
        print(f"shots-piece failed (log {log}): " + "; ".join(tries[-1]["problems"]), file=sys.stderr)
        return 1
    publish(frames, dumps, SHOTS, a.out)
    report = {"command": app, "env": {k: v for k, v in os.environ.items() if k.startswith("HEXW_")}, "attempts": tries}
    (a.out / f"{a.script.stem}-shots.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"wrote {len(frames)} JPEGs and {a.script.stem}-shots.json to {a.out}/")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
