"""Writes the swamp props' landing files beside this script from the staged GLBs: manifest.txt (the
`assets/kit/manifest.json` entries), pieces.ron.txt (the `data/pieces.ron` entries) and kit_scene.rs.txt (the
look-dev block). Then `apply.py` lands them.
Usage (repo root, after kit-build): python3 docs/checkpoints/swamp-props/handback/make.py"""
import json
import math
import pathlib
import struct

ROOT = pathlib.Path(__file__).resolve().parents[4]
HERE = pathlib.Path(__file__).resolve().parent
STAGE = ROOT / "target/kit-stage"
CELL = (8, 1)
SOLID = {"unique": True, "masks": True}
# The rotten stump is a little browner than the wood it shares an atlas with (a linear tint, mild: it reaches the moss too).
ROTTEN = {"wood": {**SOLID, "color": [1.0, 0.90, 0.78]}}
WOOD, SEDGE = {"wood": SOLID}, {"blades": {**SOLID, "alphaCutoff": 0.5, "wind": 0.06}}
# id: (map owner, slots, label, walk, crown, grows_through, at (x, z), yaw)
P = {
    "dead_tree": ("dead_tree", WOOD, "Tree", "Obstacle", True, None, (-4.2, -2.4), 0),
    "dead_tree_broken": ("dead_tree", WOOD, "Tree", "Obstacle", True, None, (0.0, -2.2), 0),
    "stump_hollow": ("dead_tree", ROTTEN, "Tree", "Obstacle", False, None, (3.6, -1.6), 0),
    "log_mossy": ("dead_tree", WOOD, "Log", "Obstacle", False, None, (-3.4, 2.2), -20),
    "sedge_swamp": ("sedge_swamp", SEDGE, None, "WalkThrough", False, 0.3, (0.3, 2.4), 0),
    "roots_bare": ("dead_tree", WOOD, None, "WalkThrough", False, 0.3, (2.9, 2.2), 0),
}


def ground(x: float, z: float) -> float:
    """forest_base's relief (the stand-in ground) at runtime (x, z): `_terrain.forest_relief`."""
    import runpy
    import sys
    sys.path.insert(0, str(ROOT / "scripts/blender"))
    sys.path.insert(0, str(ROOT / "scripts/blender/kit"))
    return runpy.run_path(str(ROOT / "scripts/blender/kit/_terrain.py"))["forest_relief"](x, -z)


def meshes(piece: str) -> dict:
    """{mesh name: triangles in the runtime frame} of the staged GLB."""
    data = (STAGE / piece / f"{piece}.glb").read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    j, base = json.loads(data[20:20 + n]), 28 + n

    def read(i: int) -> list:
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        w = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        f = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[a["componentType"]]
        size = struct.calcsize(f) * w
        step = v.get("byteStride", size)
        at = base + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from(f"<{w}{f}", data, at + k * step) for k in range(a["count"])]

    out = {}
    for m in j["meshes"]:
        tris = []
        for p in m["primitives"]:
            pos, idx = read(p["attributes"]["POSITION"]), [i[0] for i in read(p["indices"])]
            tris += [[pos[i] for i in idx[k:k + 3]] for k in range(0, len(idx), 3)]
        out[m["name"]] = tris
    return out


def reach(tris: list) -> float:
    return max(math.hypot(p[0], p[2]) for t in tris for p in t)


manifest, ron, rows = [], [], []
for pid, (own, slots, label, walk, crown, through, at, yaw) in P.items():
    m = meshes(pid)
    reach_g = math.ceil((reach(m[f"{pid}_collider"]) + 0.005) * 100) / 100
    top = max(reach(m[f"{pid}_lod{i}"]) for i in range(3))
    crown_m = math.ceil((top + 0.005) * 100) / 100 if crown else 0.0
    slot = ",\n                 ".join(f'"{pid}_{k}": ' + json.dumps(v).replace("{", "{ ").replace("}", " }")
                                     for k, v in slots.items())
    maps = ", ".join(f'"{c}": "p1/{own}/{own}.{c}"' for c in ("albedo", "normal", "orm", "masks"))
    manifest.append(f'    {{ "id": "{pid}", "pack": "swamp", "kind": "prop", "glb": "p1/{pid}/{pid}.glb",\n'
                    f'      "provenance": "assets-source/kit/{pid}/provenance.json",\n'
                    f'      "slots": {{ {slot} }},\n      "maps": {{ {maps} }} }}')
    ron.append(f'''        (
            id: "{pid}",
            label: {f"Some({label})" if label else "None"},
            rise: Building(floors: 2),
            walk: Some({walk}),
            variants: [],
            variant_weights: None,
            verge_variant_weights: None,
            hero_variants: [],
            footprint: Some((ground: {reach_g}, crown: {crown_m})),
            ground_box: None,
            fence: None,
            posts: [],
            declared_parts: None,
            showcase: Placed,
            perches: false,
            herd: None,
            rock_base: None,
            floor_slots: [@FLOOR@],
            grows_through: {f"Some({through})" if through else "None"},
        ),
''')
    rows.append(f'    ("{pid}", [{float(at[0])}, {float(at[1])}], {float(yaw)}, {ground(*at):.3f}),\n')
(HERE / "manifest.txt").write_text(",\n".join(manifest) + "\n")
(HERE / "pieces.ron.txt").write_text("".join(ron))
(HERE / "kit_scene.rs.txt").write_text(f'''fn block_swamp_props(v: &mut Vec<Placement>) {{
    // The swamp scatter set (refs approved 2026-12-24) in ref-3's two rows at ({CELL[0]}, {CELL[1]}), east of the
    // tundra props.
    v.push(place("@GROUND@", {CELL[0]}, {CELL[1]}, 0));
    for &(piece, at, yaw_deg, y) in SWAMP_PROPS {{
        v.push(Placement {{
            y,
            ..hero(piece, {CELL[0]}, {CELL[1]}, at, yaw_deg)
        }});
    }}
}}

/// (piece, at, yaw, height) of the swamp props at ({CELL[0]}, {CELL[1]}).
const SWAMP_PROPS: &[(&str, [f32; 2], f32, f32)] = &[
{"".join(rows)}];

''')
print("wrote manifest.txt, pieces.ron.txt, kit_scene.rs.txt")
