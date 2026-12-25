"""Writes the tundra props' two shot scripts for the kit scenario: kit.json, the review views, and
birch-motion.json, runs of consecutive frames that birch_motion.py measures (shoot both with
`--clock fixed`: on the real clock a capture takes over a second, so the wind moves far between frames). The props stand on cell
(7, 1) (`handback/kit_scene.rs.txt`). From the repo root: python3 docs/checkpoints/tundra-props/make_shots.py"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
X, Z = 27.7128 * 7.5, 24.0
c: list[dict] = []


def cam(pos, at, name: str, wait: int = 20) -> None:
    c.append({"cmd": "camera", "pos": [round(X + pos[0], 2), pos[1], round(Z + pos[2], 2)],
              "look_at": [round(X + at[0], 2), at[1], round(Z + at[2], 2)]})
    c.append({"cmd": "wait", "frames": wait})
    c.append({"cmd": "screenshot", "name": name})


def start() -> None:
    c.clear()
    c.extend([{"cmd": "scenario", "name": "kit"}, {"cmd": "wait", "frames": 240}])


def end(name: str) -> None:
    c.extend([{"cmd": "wait", "frames": 20}, {"cmd": "exit"}])
    (HERE / f"{name}.json").write_text("[\n" + ",\n".join("  " + json.dumps(x) for x in c) + "\n]\n")


FAMILY = ((0.2, 5.6, 12.4), (0.0, 0.5, 0.0))


def main() -> None:
    start()
    cam(*FAMILY, "tp-family")
    cam((14, 24, 34), (0, 0, 0), "tp-play")
    cam((-3.4, 1.7, 3.4), (-3.6, 1.0, -2.4), "tp-large-sun")
    cam((-6.4, 1.7, -7.6), (-3.6, 1.0, -2.4), "tp-large-shade")
    cam((0.9, 1.15, 1.2), (0.7, 0.5, -2.0), "tp-birch-sun")
    cam((-0.6, 1.2, -5.4), (0.7, 0.5, -2.0), "tp-birch-shade")
    cam((3.5, 1.1, 0.9), (3.2, 0.35, -1.8), "tp-birch-b")
    cam((-2.7, 1.3, 5.4), (-2.9, 0.35, 2.2), "tp-small-sun")
    cam((-4.2, 1.3, -0.4), (-2.9, 0.35, 2.2), "tp-small-shade")
    cam((0.3, 1.2, 4.6), (0.1, 0.12, 2.2), "tp-scree")
    cam((3.0, 1.2, 4.6), (2.8, 0.12, 2.2), "tp-moss")
    cam((5.6, 1.7, 7.4), (-0.6, 0.8, -1.0), "tp-eye")
    for name, d in (("tp-far-170", 170), ("tp-far-420", 420)):
        cam((0.12 * d, round(0.45 * d, 1), round(0.885 * d, 1)), (1.6, 0.4, -1.0), name, 40)
    for season in ("autumn", "winter"):
        c.extend([{"cmd": "set_season", "season": season}, {"cmd": "wait", "frames": 420}])
        cam(*FAMILY, f"tp-{season}")
        cam((14, 24, 34), (0, 0, 0), f"tp-{season}-play")
    end("kit")

    start()
    for dist in (60, 110):  # held, then drifting 5 cm a frame, as docs/checkpoints/desert/shrub-motion.json
        pos, at = (3.0 * dist / 60, 39.0 * dist / 60, 45.6 * dist / 60), (0.0, 0.4, 0.0)
        for mode, step in (("held", 0.0), ("drift", 0.05)):
            for k in range(16):
                s = step * k
                cam((pos[0] + s, round(pos[1], 2), pos[2]), (at[0] + s, at[1], at[2]), f"birch-{mode}-{dist}-{k:02d}", 1 if k else 60)
    end("birch-motion")


main()
