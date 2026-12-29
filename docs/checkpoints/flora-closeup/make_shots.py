"""Writes the flora close-up scripts in this folder: the plant pieces from a standing person's eye (1.7 m), with the sun
behind the camera, ahead of it and to either side. kit.json is the kit scenario's showcase, play.json a real world at seed 1
(a wheat field with hedges on three edges, a beach, a forest). Run from the repo root, after
`KIT_LAYOUT=<layout.json> cargo test -p hex-render --features gate-tools --lib the_layout_can_be_exported`:
python3 docs/checkpoints/flora-closeup/make_shots.py <layout.json>"""
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
SUN = 34.4  # azimuth of the noon sun from +x toward +z (hex_render::lighting::KIT_SUN_DIR)
SIDES = {"behind": 0, "left": 90, "ahead": 180, "right": 270}  # where the sun stands for the viewer
layout = json.loads(pathlib.Path(sys.argv[1]).read_text())
first = {}
for p in layout:
    first.setdefault(p["piece"], p)


def shot(name, eye, aim, wait=24):
    return [{"cmd": "camera", "pos": [round(v, 3) for v in eye], "look_at": [round(v, 3) for v in aim]},
            {"cmd": "wait", "frames": wait}, {"cmd": "screenshot", "name": f"fl-{name}"}, {"cmd": "wait", "frames": 2}]


def around(piece, dist, up, sides=tuple(SIDES)):
    p, out = first[piece], []
    for s in sides:
        a = math.radians(SUN + SIDES[s])
        out += shot(f"{piece}-{s}", (p["x"] + dist * math.cos(a), p["y"] + 1.7, p["z"] + dist * math.sin(a)),
                    (p["x"], p["y"] + up, p["z"]))
    return out


def far(piece, up, sides=("behind", "left", "ahead")):
    """From 4.5 m, the lower view of a clump."""
    p, out = first[piece], []
    for s in sides:
        a = math.radians(SUN + SIDES[s])
        out += shot(f"{piece}-far-{s}", (p["x"] + 4.5 * math.cos(a), p["y"] + 1.7, p["z"] + 4.5 * math.sin(a)),
                    (p["x"], p["y"] + up, p["z"]))
    return out


def play_view(piece, dist=26.0, pitch=50):
    p, e, a = first[piece], math.radians(pitch), math.radians(60)
    h = dist * math.cos(e)
    return shot(f"{piece}-play", (p["x"] + h * math.cos(a), dist * math.sin(e), p["z"] + h * math.sin(a)), (p["x"], 0, p["z"]))


def write(name, cmds):
    (HERE / name).write_text("[\n" + ",\n".join("  " + json.dumps(c) for c in cmds) + "\n]\n")
    print(name, sum(c["cmd"] == "screenshot" for c in cmds), "shots")


END = [{"cmd": "wait", "frames": 5}, {"cmd": "exit"}]
kit = [{"cmd": "wait", "frames": 300}]
for i in ("wildflower_clump", "wildflower_clump_b", "wildflower_clump_c"):
    kit += around(i, 1.7, 0.2)
for i in ("wildflower_single", "wildflower_single_b", "wildflower_single_c", "wildflower_single_d", "wildflower_single_e"):
    kit += around(i, 1.2, 0.5, ("behind", "ahead"))
for i in ("beach_dunegrass", "beach_dunegrass_b", "beach_dunegrass_c"):
    kit += around(i, 1.9, 0.4)
kit += far("wildflower_clump", 0.2) + far("beach_dunegrass", 0.4) + far("wildflower_single", 0.5)
kit += play_view("wildflower_clump") + play_view("beach_dunegrass")
for i in ("sapling_spruce", "sapling_spruce_b", "sapling_spruce_c"):
    kit += around(i, 2.0, 1.4)
for i in ("hedge_run", "hedge_end", "hedge_bend", "hedge_junction", "hedge_oak"):
    p = first[i]
    for k, deg in enumerate((90, 270)):
        a = math.radians(deg)
        kit += shot(f"{i}-{k}", (p["x"] + 4.2 * math.cos(a), 1.7, p["z"] + 4.2 * math.sin(a)), (p["x"], 1.0, p["z"]))
write("kit.json", kit + END)
season = [{"cmd": "wait", "frames": 300}]
for i, d, up in (("wildflower_clump", 1.7, 0.2), ("wildflower_single", 1.2, 0.5), ("beach_dunegrass", 1.9, 0.4),
                 ("beach_dunegrass_b", 1.9, 0.4), ("beach_dunegrass_c", 1.9, 0.4),
                 ("sapling_spruce", 2.2, 1.2)):
    season += around(i, d, up, ("behind", "ahead"))
p = first["hedge_run"]
for s, (dx, dz) in {"side": (2.9, 1.0), "end": (0.6, 4.2)}.items():
    season += shot(f"hedge_run-{s}", (p["x"] + dx, 1.7, p["z"] + dz), (p["x"], 0.9, p["z"]))
p = first["wheat_field"]
for s, k in (("behind", 1), ("ahead", -1)):
    season += shot(f"wheat_field-{s}", (p["x"] + 12.6 * k, 1.7, p["z"] + 3.0 * k), (p["x"] + 7 * k, 0.6, p["z"] + 0.5 * k))
write("kit-season.json", season + END)  # with --season winter and --season autumn
cause = [{"cmd": "wait", "frames": 300}]
for i in ("wildflower_clump", "beach_dunegrass", "straw_tuft"):
    cause += around(i, 1.8, 0.3)
write("kit-cause.json", cause + END)  # one run each with the default flags, --tier medium and --shadows off


def at(q, r, dx=0.0, dz=0.0):
    return 16 * math.sqrt(3) * (q + r / 2) + dx, 24.0 * r + dz


def eye(name, e, a, up=0.7):
    return shot(name, (e[0], 1.7, e[1]), (a[0], up, a[1]), 45)


def world(*rows):
    out = [{"cmd": "new_world"}, {"cmd": "wait", "frames": 20}]
    for tile, *cells in rows:
        out.append({"cmd": "select_tile", "id": tile})
        out += [{"cmd": "place", "q": q, "r": r} for q, r in cells]
    return out + [{"cmd": "toggle", "what": "photo"}, {"cmd": "photo", "dof": "off", "fov": 60, "pause_agents": False},
                  {"cmd": "hover", "q": 16, "r": -14}, {"cmd": "set_time_of_day", "hour": 13.0, "auto": False},
                  {"cmd": "wait", "frames": 420}]


# Seed 1 puts hedges on world edges 0, 1 and 2 of the field at (0, 1) and walls on the rest: bends at its corners 0 and 1, an
# end at its corners 2 and 5. The corners sit 16 m from its centre at 30 + 60 j degrees.
F = (0, 1)
play = world(("wheat_field", F), ("meadow", (1, 1), (0, 2), (-1, 2), (-1, 1), (1, 0)))
for k, (e, a) in enumerate((((12.6, 3.5), (7, 0.5)), ((12.4, -4.5), (8, -1)), ((-12.4, 4), (-7, 0.5)), ((-12.2, -1.8), (-9, -1.8)),
                            ((3, 11.9), (1.5, 8)), ((9.2, 9.4), (6, 5)))):
    play += eye(f"wheat-{k}", at(*F, *e), at(*F, *a))
for name, j, spots in (("bend", 1, ((0, 3.2), (2.6, 1.6), (-2.6, 1.6), (0, -3.0))), ("end", 2, ((-3.0, 0.6), (-1.4, 2.8), (1.4, -2.8))),
                       ("bend2", 0, ((2.8, 1.6), (0.4, 3.2))), ("end2", 5, ((2.8, -1.0), (2.9, 1.8), (-2.4, 1.4)))):
    t = math.radians(30 + 60 * j)
    c = at(*F, 16 * math.cos(t), 16 * math.sin(t))
    for k, (dx, dz) in enumerate(spots):
        play += eye(f"hedge-{name}-{k}", (c[0] + dx, c[1] + dz), c, 1.0)
play += shot("wheat-play", (13.86, 48, 74), (13.86, 0, 24), 45)
play += [{"cmd": "dump_state", "name": "fl-state"}]
write("play.json", play + END)
