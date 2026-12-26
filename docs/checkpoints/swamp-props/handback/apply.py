"""Lands the swamp props in a checkout: the manifest entries, data/pieces.ron, the kit scenario block, the `swamp`
pack, the sedge's season lists and the walk label rows. Edits find their place by structure, so another branch
that added a pack, a piece or a season entry first does not stop them. What is already there is skipped, and a
second run changes nothing.

`--ground` is the base the props stand on in the look-dev layout, `--floors` the slots each may stand on in a
scatter rule (comma separated). Their defaults are the stand-in: forest_base and its floor.
On the swamp: `--ground swamp_base --floors swamp_peat`, and refit the heights
in `SWAMP_PROPS`, which are forest_base's relief. Re-running with other values rewrites both; without them, what is there stays.

`kit_layout_is_the_pinned_vector` prints the new length and hash to pin after the block lands. Not applied
here: tile rules, scatter bands and the steepest ground under each piece (`slope.py` beside this folder), and
the dead tree's perches (README.md beside it).
Usage (repo root): python3 docs/checkpoints/swamp-props/handback/apply.py [--ground <base piece>] [--floors a,b]"""
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
IDS = ("dead_tree", "dead_tree_broken", "stump_hollow", "log_mossy", "sedge_swamp", "roots_bare")


def opt(name: str, default: str) -> str:
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def write(path: str, old: str, new: str) -> None:
    print(f"{path}: {'already applied' if old == new else 'applied'}")
    if old != new:
        pathlib.Path(path).write_text(new)


def once(path: str, s: str, pattern: str, repl, flags: int = 0) -> str:
    out, n = re.subn(pattern, repl, s, flags=flags)
    assert n == 1, f"{path}: anchor found {n} times: {pattern!r}"
    return out


def manifest() -> None:
    path = "assets/kit/manifest.json"
    old = s = pathlib.Path(path).read_text()
    have = {p["id"] for p in json.loads(s)["pieces"]}
    entries = re.split(r",\n(?=    \{ \"id\")", (HERE / "manifest.txt").read_text().rstrip("\n"))
    new = [e for e in entries if json.loads(e)["id"] not in have]
    for e in entries:
        if e not in new:  # an older landing: its entry becomes this one
            s = once(path, s, rf'    \{{ "id": "{json.loads(e)["id"]}",.*?\}} \}}(?=,\n    \{{ "id"| \] \}}\n)', lambda _, e=e: e, re.S)
    if new:
        s = once(path, s, r" \] \}\n\Z", lambda _: ",\n" + ",\n".join(new) + " ] }\n")
    json.loads(s)
    write(path, old, s)


def pieces() -> None:
    path = "data/pieces.ron"
    old = s = pathlib.Path(path).read_text()
    floors = ", ".join(f'"{f}"' for f in opt("--floors", "forest_base_floor").split(","))
    for block in re.findall(r"        \(\n.*?\n        \),\n", (HERE / "pieces.ron.txt").read_text(), re.S):
        block = block.replace("@FLOOR@", floors)
        name = re.search(r'id: "(\w+)"', block)[1]
        mine = rf'        \(\n            id: "{name}",\n.*?\n        \),\n'
        if have := re.search(mine, s, re.S):
            if "--floors" not in sys.argv:  # keep the slots the ground gave it
                block = re.sub(r"floor_slots: \[.*?\]", lambda _, h=have: re.search(r"floor_slots: \[.*?\]", h[0], re.S)[0], block, flags=re.S)
            s = once(path, s, mine, lambda _, b=block: b, re.S)
        else:
            s = once(path, s, r"    \],\n    parts: \[\n", lambda m, b=block: b + m[0])
    write(path, old, s)


def showcase() -> None:
    path = "crates/hex-render/src/kit_scene.rs"
    old = s = pathlib.Path(path).read_text()
    block = (HERE / "kit_scene.rs.txt").read_text().replace("@GROUND@", opt("--ground", "forest_base"))
    if "fn block_swamp_props" in s:
        s = once(path, s, r"(fn block_swamp_props.*?v\.push\(place\(\")\w+", lambda m: m[1] + opt("--ground", "forest_base"), re.S) \
            if "--ground" in sys.argv else s
    else:
        s = once(path, s, r"((?:    block_\w+\(&mut v\);\n)+)", lambda m: m[1] + "    block_swamp_props(&mut v);\n")
        s = once(path, s, r"fn block_waterfalls\(", lambda m: block + m[0])
    write(path, old, s)


def packs() -> None:
    path = "crates/hex-assets/src/kit_manifest.rs"
    old = s = pathlib.Path(path).read_text()
    m = re.search(r"pub const PACKS: \[&str; (\d+)\] = \[\n(.*?),?\n\];", s, re.S)
    if '"swamp"' not in m[2]:
        s = s.replace(m[0], f'pub const PACKS: [&str; {int(m[1]) + 1}] = [\n{m[2]}, "swamp",\n];')
    write(path, old, s)
    path = "crates/hex-play/src/play/packs.rs"
    old = s = pathlib.Path(path).read_text()
    m = re.search(r'(?<=vec!\[\n)( +)(CORE_PACK, "props", "forest".*?),?\n(?= +\])', s, re.S)
    if '"swamp"' not in m[0]:
        s = s.replace(m[0], f'{m[1]}{m[2]},\n{m[1]}"swamp"\n')
    write(path, old, s)


def seasons() -> None:
    """The sedge turns straw in autumn, as the reeds do, and keeps its green under a dusting of snow."""
    path = "crates/hex-render/src/hooks.rs"
    old = s = pathlib.Path(path).read_text()
    for name in ("EVERGREEN_PIECES", "STRAW_PIECES"):
        m = re.search(rf"pub const {name}: \[&str; \d+\] = \[(.*?)\];", s, re.S)
        ids = re.findall(r'"(\w+)"', m[1])
        if "sedge_swamp" not in ids:
            ids.append("sedge_swamp")
            s = s.replace(m[0], f"pub const {name}: [&str; {len(ids)}] = [\n" + "".join(f'    "{i}",\n' for i in ids) + "];")
    write(path, old, s)


def labels() -> None:
    path = "crates/hex-play/src/walk/tests.rs"
    old = s = pathlib.Path(path).read_text()
    if '"dead_tree*"' not in s:
        s = once(path, s, r'        \("tree_\*", "tree"\),\n', lambda m: m[0] + '        ("dead_tree*", "tree"),\n        ("stump_*", "tree"),\n')
    write(path, old, s)


for step in (manifest, pieces, showcase, packs, seasons, labels):
    step()
