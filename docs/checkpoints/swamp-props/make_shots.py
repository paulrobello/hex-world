"""Writes the swamp props' shot scripts for the kit scenario: kit.json, the review views, and motion.json,
runs of consecutive frames that motion.py measures (shoot both with `--clock fixed --water_clock fixed`: on the
real clock a capture takes over a second, so the wind moves far between frames). The props stand on cell
(8, 1) (`handback/kit_scene.rs.txt`), the tundra's on (7, 1) in the same frames.
From the repo root: python3 docs/checkpoints/swamp-props/make_shots.py"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
X, Z = 27.7128 * 8.5, 24.0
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


FAMILY = ((0.0, 6.6, 14.6), (-0.3, 1.7, -0.4))
PLAY = ((12, 32, 37), (-1.0, 1.0, 0.0))


def main() -> None:
    start()
    cam(*FAMILY, "sp-family")
    cam(*PLAY, "sp-play-50")
    cam((25, 70, 81), (-3.0, 1.0, 0.0), "sp-play-110")
    cam((-2.2, 2.0, 3.6), (-4.2, 2.6, -2.4), "sp-tree-sun")
    cam((-9.4, 2.0, -7.0), (-4.2, 2.6, -2.4), "sp-tree-shade")
    cam((-3.0, 1.5, 0.6), (-4.2, 0.45, -2.4), "sp-tree-foot")
    cam((1.4, 1.9, 2.6), (0.4, 1.4, -2.2), "sp-broken-sun")
    cam((-2.6, 1.9, -6.6), (0.4, 1.4, -2.2), "sp-broken-shade")
    cam((4.2, 2.3, 1.5), (3.6, 0.55, -1.6), "sp-stump-sun")
    cam((1.7, 1.5, -4.6), (3.6, 0.55, -1.6), "sp-stump-shade")
    cam((-2.6, 1.7, 5.7), (-3.4, 0.3, 2.2), "sp-log-sun")
    cam((-5.4, 1.4, -0.9), (-3.4, 0.3, 2.2), "sp-log-shade")
    cam((0.7, 1.3, 4.7), (0.3, 0.3, 2.4), "sp-sedge")
    cam((3.2, 1.2, 4.3), (2.9, 0.2, 2.2), "sp-roots")
    cam((5.8, 1.7, 8.6), (-1.4, 1.5, -1.4), "sp-eye")
    cam((6.0, 17.0, 19.0), (0.0, 0.5, 0.0), "sp-26")
    for name, d in (("sp-far-170", 170), ("sp-far-420", 420)):
        cam((0.12 * d, round(0.45 * d, 1), round(0.885 * d, 1)), (-1.0, 1.0, -1.0), name, 40)
    for season in ("autumn", "winter"):
        c.extend([{"cmd": "set_season", "season": season}, {"cmd": "wait", "frames": 420}])
        cam(*FAMILY, f"sp-{season}")
        cam(*PLAY, f"sp-{season}-play")
    end("kit")

    start()
    for dist in (60, 110, 170):  # held, then drifting 5 cm a frame, as docs/checkpoints/tundra-props/birch-motion.json
        pos, at = (3.0 * dist / 60, 39.0 * dist / 60, 45.6 * dist / 60), (-13.0, 0.4, 0.0)
        for mode, step in (("held", 0.0), ("drift", 0.05)):
            for k in range(16):
                s = step * k
                cam((pos[0] + at[0] + s, round(pos[1], 2), pos[2]), (at[0] + s, at[1], at[2]), f"swamp-{mode}-{dist}-{k:02d}", 1 if k else 60)
    end("motion")


main()
