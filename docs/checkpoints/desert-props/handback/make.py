"""Writes the desert props' landing files beside this script from the staged GLBs and reports:
manifest.txt (the `assets/kit/manifest.json` entries), pieces.ron.txt (the `data/pieces.ron` entries)
and kit_scene.rs.txt (the look-dev block), then `apply.py` lands them.
Usage (repo root, after kit-build): python3 docs/checkpoints/desert-props/handback/make.py"""
import json
import math
import pathlib
import struct

ROOT = pathlib.Path(__file__).resolve().parents[4]
HERE = pathlib.Path(__file__).resolve().parent
STAGE = ROOT / "target/kit-stage"
CELL = (6, 1)
SAND = "desert_base_sand"  # placeholder: the ground agent's sand slot
# id: (map owner, slots, label, walk, crown, at (x, z), the meadow relief there)
CARDS = {"unique": True, "masks": True, "alphaCutoff": 0.5}
SKIN = {"unique": True, "masks": True}
P = {
    "cactus_saguaro": ("cactus_saguaro", {"skin": SKIN, "spines": CARDS}, "Tree", "Obstacle", True, (-5.5, -3.0), -0.002),
    "cactus_saguaro_b": ("cactus_saguaro", {"skin": SKIN, "spines": CARDS}, "Tree", "Obstacle", True, (-7.5, 4.6), 0.0),
    "cactus_column": ("cactus_saguaro", {"skin": SKIN, "spines": CARDS}, "Tree", "Obstacle", False, (-1.6, -3.4), -0.002),
    "cactus_barrel": ("cactus_saguaro", {"skin": SKIN, "spines": CARDS}, "Tree", "Obstacle", False, (-4.6, 1.8), 0.0),
    "cactus_prickly": ("cactus_saguaro", {"skin": SKIN}, "Tree", "Obstacle", False, (-1.8, 2.0), -0.097),
    "shrub_desert": ("shrub_desert", {"leaves": {**CARDS, "wind": 0.12}}, None, "WalkThrough", False, (1.4, 2.2), -0.056),
    "shrub_desert_b": ("shrub_desert", {"leaves": {**CARDS, "wind": 0.12}}, None, "WalkThrough", False, (0.4, 5.6), 0.0),
    "sandstone_large": ("sandstone_large", {"rock": SKIN}, "Rock", "Obstacle", False, (3.4, -2.8), -0.093),
    "sandstone_small": ("sandstone_large", {"rock": SKIN}, "Rock", "Obstacle", False, (4.6, 2.2), 0.0),
    "sandstone_small_b": ("sandstone_large", {"rock": SKIN}, "Rock", "Obstacle", False, (4.0, 5.8), 0.0),
}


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


def outline(tris: list, sides: int = 12) -> list:
    """A convex counter-clockwise 12-gon round the y = 0 slice, every side touching it: the slice's
    hull with its flattest corners merged by extending the neighbouring sides."""
    pts = set()
    for t in tris:
        for k in range(3):
            a, b = t[k], t[(k + 1) % 3]
            if a[1] != b[1] and a[1] * b[1] <= 0:
                s = a[1] / (a[1] - b[1])
                pts.add((a[0] + (b[0] - a[0]) * s, a[2] + (b[2] - a[2]) * s))
    pts = sorted(pts)

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    def half(ps):
        h = []
        for p in ps:
            while len(h) > 1 and cross(h[-2], h[-1], p) <= 1e-7:
                h.pop()
            h.append(p)
        return h[:-1]
    hull = half(pts) + half(pts[::-1])
    while len(hull) > sides:  # drop the side whose removal adds the least area
        best = None
        n = len(hull)
        for k in range(n):
            a, b, c, d = (hull[(k + i) % n] for i in range(4))
            u, v = (b[0] - a[0], b[1] - a[1]), (d[0] - c[0], d[1] - c[1])
            den = u[0] * v[1] - u[1] * v[0]
            if den <= 1e-9:
                continue
            s = ((c[0] - a[0]) * v[1] - (c[1] - a[1]) * v[0]) / den
            q = (a[0] + u[0] * s, a[1] + u[1] * s)
            area = cross(b, q, c)
            if s >= 1 and (best is None or area < best[0]):
                best = (area, k, q)
        _, k, q = best
        i, j = (k + 1) % n, (k + 2) % n
        hull[i] = q
        del hull[j]
    c = (sum(p[0] for p in hull) / len(hull), sum(p[1] for p in hull) / len(hull))
    grow = 1 + 0.0015 / min(math.dist(p, c) for p in hull)
    return [(round(c[0] + (p[0] - c[0]) * grow, 4), round(c[1] + (p[1] - c[1]) * grow, 4)) for p in hull]


manifest, ron, rows = [], [], []
for pid, (own, slots, label, walk, crown, at, y) in P.items():
    m = meshes(pid)
    ground = math.ceil((reach(m[f"{pid}_collider"]) + 0.005) * 100) / 100
    top = max(reach(m[f"{pid}_lod{i}"]) for i in range(3))
    crown_m = math.ceil((top + 0.005) * 100) / 100 if crown else 0.0
    slot = ",\n                 ".join(f'"{pid}_{k}": ' + json.dumps(v).replace("{", "{ ").replace("}", " }")
                                     for k, v in slots.items())
    maps = ", ".join(f'"{c}": "p1/{own}/{own}.{c}"' for c in ("albedo", "normal", "orm", "masks"))
    manifest.append(f'    {{ "id": "{pid}", "pack": "desert", "kind": "prop", "glb": "p1/{pid}/{pid}.glb",\n'
                    f'      "provenance": "assets-source/kit/{pid}/provenance.json",\n'
                    f'      "slots": {{ {slot} }},\n      "maps": {{ {maps} }} }}')
    base = "None"
    if label == "Rock":
        base = "Some((\n" + "".join(f"                ({x}, {z}),\n"
                                    for x, z in outline(m[f"{pid}_lod0"] + m[f"{pid}_collider"])) + "            ))"
    ron.append(f'''        (
            id: "{pid}",
            label: {f"Some({label})" if label else "None"},
            rise: Building(floors: 2),
            walk: Some({walk}),
            variants: [{f'"{pid}_b"' if f"{pid}_b" in P else ""}],
            variant_weights: None,
            verge_variant_weights: None,
            hero_variants: [],
            footprint: Some((ground: {ground}, crown: {crown_m})),
            ground_box: None,
            fence: None,
            posts: [],
            declared_parts: None,
            showcase: Placed,
            perches: false,
            herd: None,
            rock_base: {base},
            floor_slots: [{"" if pid.endswith("_b") else f'"{SAND}"'}],
            grows_through: None,
        ),
''')
    rows.append(f'    ("{pid}", [{float(at[0])}, {float(at[1])}], 0.0, {y}),\n')
(HERE / "manifest.txt").write_text(",\n".join(manifest) + "\n")
(HERE / "pieces.ron.txt").write_text("".join(ron))
(HERE / "kit_scene.rs.txt").write_text(f'''fn block_desert_props(v: &mut Vec<Placement>) {{
    // The desert scatter set (refs approved 2026-12-24) in ref-3's two rows on its own ground at
    // ({CELL[0]}, {CELL[1]}), east of the tunnel bores.
    v.push(place("meadow_base", {CELL[0]}, {CELL[1]}, 0));
    for &(piece, at, yaw_deg, y) in DESERT_PROPS {{
        v.push(Placement {{
            y,
            ..hero(piece, {CELL[0]}, {CELL[1]}, at, yaw_deg)
        }});
    }}
}}

/// (piece, at, yaw, height) of the desert props at ({CELL[0]}, {CELL[1]}).
const DESERT_PROPS: &[(&str, [f32; 2], f32, f32)] = &[
{"".join(rows)}];

''')
print("wrote manifest.txt, pieces.ron.txt, kit_scene.rs.txt")
