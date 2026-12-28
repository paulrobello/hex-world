"""Writes town-crossing.json, the engine's review script of the crossing: scratch_tile.py has put it under both town
streets at (0, 1) and (1, 1). Run from the repo root."""
import json
import pathlib

HERE = pathlib.Path(__file__).parent
X, Z = 13.856, 24.0  # the first tile's centre
out = [{"cmd": "scenario", "name": "play"}, {"cmd": "wait", "frames": 60}]
for q, tile in ((0, "town_street"), (1, "town_street"), (2, "road_straight"), (-1, "road_straight")):
    out += [{"cmd": "select_tile", "id": tile}, {"cmd": "place", "q": q, "r": 1}]
for q, r in ((1, 0), (2, 0), (-1, 2), (0, 2), (1, 2)):
    out += [{"cmd": "select_tile", "id": "meadow"}, {"cmd": "place", "q": q, "r": r}]
out += [{"cmd": "wait", "frames": 900}]


def shot(name, pos, look, wait=20):
    out.extend([{"cmd": "camera", "pos": [X + pos[0], pos[1], Z + pos[2]], "look_at": [X + look[0], look[1], Z + look[2]]},
                {"cmd": "wait", "frames": wait}, {"cmd": "screenshot", "name": name}])


shot("play-scene", (-19, 15, 5.5), (1, 0, -0.3))
shot("play-ref2", (-3.3, 1.9, 5.0), (0.3, 0.05, 1.3))
shot("play-kerb", (-3.6, 1.5, 5.2), (-1.4, 0.1, 3.3))
shot("play-kerb-road", (0.3, 1.5, 0.6), (2.0, 0.1, 3.4))
shot("play-bars", (-2.6, 1.7, 1.6), (0.2, 0.1, -0.4))
shot("play-drive", (-9, 1.7, 1.5), (3, 0.1, 0))
shot("play-top", (0, 24, 0.1), (0, 0, 0))
shot("play-overview", (-40, 70, 75), (6, 0, 0))
shot("play-seam", (9.0, 1.9, 1.5), (5.0, 0.1, -1.0))
for d, name in ((90, "lod0"), (170, "lod1"), (420, "lod2")):  # past the LOD switches at 150 m and 400 m, down the road
    for i in range(3):  # shimmer: the camera creeps
        shot(f"play-{name}-{i}", (-0.80 * d - 0.07 * i, 0.60 * d, 0.03 * i), (0, 0, 0), 6)
# Beyond 6 m along the road the kerb and the dashes are road_straight_edge's: the crossing must wet and whiten as they do.
for name, weather in (("wet", {"wetness": 1.0, "snow_lying": 0.0}), ("snow", {"wetness": 0.0, "snow_lying": 0.6})):
    out += [{"cmd": "set_weather", **weather}, {"cmd": "wait", "frames": 30}, {"cmd": "set_weather", **weather}]
    shot(f"play-{name}", (-2.6, 2.2, 1.8), (2.5, 0.1, -1.2), 2)
out.append({"cmd": "exit"})
(HERE / "town-crossing.json").write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in out) + "\n]\n")
