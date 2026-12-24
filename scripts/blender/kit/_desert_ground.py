"""Shared geometry and colour of the desert ground: desert_base and the desert_desert_edge family.

**One colour field, two sets.** Kit slots cannot blend, so the grass and sand sets would meet along a
hard line. Both carry COLOR_0 instead (`kit_material.wesl`: rgb scales the slot tint, a is the detail
weight that fades a set to its mean colour). Every point has one target colour `field`: the meadow's
grass at the rim contour, dry straw where the sets change, open sand past the fade contour. Each slot
divides it by its own mean, and the detail weight is 0 at the change, so both sets show the same flat
straw there and the line vanishes.

**One edge piece for all six edges.** forest_base's relief and contours differ under each edge, so its
overlay needs a variant per edge. Here the cap is flat (z = 0) for FLAT metres inside the border, and
the contours take the same distances at all six corner rays (`window`), so an overlay fits every edge.
The variants are spent on the corners instead (`data/sockets.ron` `corners: Taper`): beside an edge that
is not desert to desert (`_t<prev><next>`, 0 = not), the overlay's contours swing out from the seam to
the base's own at the corner ray, so the grass rim runs on round the outside of a group."""
import json
import math
import pathlib
import struct

import bpy
import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from lib import bake, collider, export, geom, hexgeo, materials, scene, uv


A = hexgeo.APOTHEM
TAN30 = math.tan(math.radians(30))
FLAT = 4.0  # the cap is level this far inside the border

# Distances from the border (m): grass to RIM, grass turning to straw over BAND, straw to sand over FADE.
RIM, BAND, FADE = 1.45, 0.95, 0.65

# Mean linear albedo of the grass set (`grass.rs` GRASS_ALBEDO_MEAN) and of the sand set
# (`mat_sand.py` albedoMeanLinear, checked by `check_means`).
GRASS_MEAN = np.array([0.0993, 0.2135, 0.0310])
SAND_MEAN = np.array([0.8492, 0.5596, 0.2232])
STRAW = np.array([0.47, 0.35, 0.125])  # where the sets change
# Manifest colour of the grass slots that carry COLOR_0: a face of theirs can reach past the change to
# open sand, so COLOR_0 (at most 1) times it must reach the sand's mean.
EDGE_TINT = np.array([8.6, 3.0, 9.2])

SNOW_SAND, WET_SAND = 0.40, 0.35  # a light dusting in winter, a little darker in rain
REPO = pathlib.Path(__file__).resolve().parents[3]


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


# --- the contours -------------------------------------------------------------------------------
def edge_angle(phi):
    """Degrees from the nearest edge's middle, in [-30, 30] (30 is a corner ray)."""
    return (np.degrees(phi) + 30.0) % 60.0 - 30.0


def window(phi):
    """1 along an edge, 0 at the corner rays, where every contour takes its plain distance."""
    return 1.0 - smooth(16.0, 27.0, np.abs(edge_angle(phi)))


def contours(phi):
    """(rim, change, sand): where the grass ends, the sets change and the open sand starts (m)."""
    w = window(phi)
    rim = RIM + w * (0.34 * np.sin(5 * phi + 1.3) + 0.20 * np.sin(11 * phi + 0.4) + 0.12 * np.sin(23 * phi + 2.1))
    change = rim + BAND + 0.2 * w * np.sin(7 * phi + 0.7)
    return rim, change, change + FADE


def taper_contours(x, y, prev_same, next_same):
    """The overlay's contours: under the border (sand everywhere) along a desert seam, out to the
    base's own at the corner ray beside an edge that is not the same pair. Edges run clockwise from
    above, so the next edge lies toward -y."""
    ang = np.degrees(np.arctan2(y, x))
    w = np.zeros_like(ang)
    if not prev_same:
        w = np.maximum(w, smooth(2.0, 30.0, ang))
    if not next_same:
        w = np.maximum(w, smooth(2.0, 30.0, -ang))
    shift = (RIM + BAND + FADE) * (1.0 - w)
    return RIM - shift, RIM + BAND - shift, RIM + BAND + FADE - shift


def border_distance(x, y):
    return A - np.max([x * math.cos(math.radians(-60 * k)) + y * math.sin(math.radians(-60 * k))
                       for k in range(6)], axis=0)


# --- the dunes ----------------------------------------------------------------------------------
# (centre x, y, half length, half width, yaw deg, height), all under a person's height.
# Two long ones, nearly side by side: three short ones read as a ring of lumps on every tile.
DUNES = ((-1.0, 2.9, 9.0, 4.4, 14.0, 1.30), (2.2, -4.9, 7.0, 3.6, -14.0, 0.80))
# Level pans the dunes leave open (centre x, y, level radius): room for a patch of cracked clay.
PANS = ((-7.0, -2.6, 2.0), (7.4, -0.6, 2.0))
LEE = 0.14  # how far the crest sits off the middle, toward the lee side


def relief(x, y):
    """Rounded dunes on level sand: 0 over the outer FLAT metres, value and slope."""
    z = np.zeros_like(np.asarray(x, float))
    for cx, cy, a, b, yaw, h in DUNES:
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        u = ((x - cx) * c + (y - cy) * s) / a
        v = (-(x - cx) * s + (y - cy) * c) / b
        v = v + LEE * (1.0 - np.clip(v * v, 0, 1)) + 0.12 * np.sin(2.0 * u + cx)  # a leaning, bending crest
        r2 = np.clip(u * u + v * v, 0.0, 1.0)
        z = np.hypot(z, h * (1.0 - r2) ** 2)  # two dunes that meet blend instead of stacking
    for px, py, r in PANS:
        z = z * smooth(r, r + 3.8, np.hypot(x - px, y - py))
    return z * smooth(FLAT, FLAT + 3.4, border_distance(x, y))


def slope(x, y, e=1e-3):
    return (float(relief(x + e, y) - relief(x - e, y)) / (2 * e), float(relief(x, y + e) - relief(x, y - e)) / (2 * e))


# --- the colour field ---------------------------------------------------------------------------
def tone(x, y):
    """(brightness, detail weight) of the open sand: slow patches inside the overlays' reach, so two
    repeats of the set never look the same; plain sand under and beside an overlay."""
    n = (np.sin(0.61 * x + 0.35 * y + 0.8) * np.cos(0.47 * y - 0.29 * x + 2.0)
         + 0.6 * np.sin(1.13 * x - 0.71 * y + 1.7) * np.cos(0.93 * y + 0.4)) / 1.6
    w = smooth(FLAT, FLAT + 2.5, border_distance(x, y))
    for px, py, r in PANS:  # plain sand where a clay patch fades out
        w = w * smooth(r, r + 1.5, np.hypot(x - px, y - py))
    return 1.0 - 0.10 * w * (0.5 - 0.5 * n), 1.0 - 0.45 * w * (0.5 + 0.5 * n)


def field(d, rim, change, sand):
    """(target linear colour, grass detail, sand detail, sandiness 0..1) at distance d."""
    a = smooth(rim, change, d)
    b = smooth(change, sand, d)
    col = GRASS_MEAN + (STRAW - GRASS_MEAN) * a[..., None]
    col = col + (SAND_MEAN - col) * b[..., None]
    return col, 1.0 - a, b, 0.5 * (a + b)


def slot_color(slot, x, y, lines):
    """COLOR_0 (n, 4) of a slot's vertices; `lines` are the contours at them."""
    col, grass_a, sand_a, _ = field(border_distance(x, y), *lines)
    if slot == "grass":
        return np.concatenate([col / (EDGE_TINT * GRASS_MEAN), grass_a[:, None]], 1)
    bright, detail = tone(x, y)
    return np.concatenate([col / SAND_MEAN * bright[:, None], (sand_a * detail)[:, None]], 1)


def masks_field(d, lines):
    """(snow, wetness) by sandiness: the meadow's plain ground on the rim, dry sand inside."""
    s = field(d, *lines)[3]
    return 1.0 + (SNOW_SAND - 1.0) * s, 0.6 + (WET_SAND - 0.6) * s


def check_means():
    """The sand mean both this file and the shader's detail fade rest on is the committed set's."""
    rep = json.loads((REPO / "assets-source/kit/materials/sand/bake-report.json").read_text())
    got = np.array(rep["stats"]["albedoMeanLinear"])
    assert np.abs(got - SAND_MEAN).max() < 0.002, f"SAND_MEAN {SAND_MEAN} is not mat_sand.py's {got}"


def add_color0(path, color_of):
    """Appends COLOR_0 (FLOAT VEC4) to the primitives of the materials in `color_of` {material name:
    f(x, y) -> (n, 4)} in every LOD of the exported GLB (runtime (x, y, z) is Blender (x, -z, y)): Blender's own colour
    export is normalized 16-bit, which the runtime rejects."""
    data = pathlib.Path(path).read_bytes()
    jlen = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + jlen])
    boff = 20 + jlen
    blob = bytearray(data[boff + 8:boff + 8 + struct.unpack_from("<I", data, boff)[0]])
    mats = [m["name"] for m in j["materials"]]
    acc, views = j["accessors"], j["bufferViews"]
    for mesh in j["meshes"]:
        if "_lod" not in mesh.get("name", ""):
            continue
        for prim in mesh["primitives"]:
            slot = mats[prim["material"]]
            if slot not in color_of:
                continue
            a = acc[prim["attributes"]["POSITION"]]
            bv = views[a["bufferView"]]
            start = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
            assert bv.get("byteStride", 12) == 12 and a["componentType"] == 5126
            p = np.frombuffer(bytes(blob[start:start + 12 * a["count"]]), "<f4").reshape(-1, 3).astype(float)
            x, y = p[:, 0], -p[:, 2]
            col = color_of[slot](x, y)
            assert col.min() > -1e-6 and col.max() < 1.0 + 1e-6, (mesh["name"], slot, col.min(0), col.max(0))
            while len(blob) % 4:
                blob.append(0)
            vals = np.round(np.clip(col, 0, 1), 6).astype("<f4").tobytes()
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(vals), "target": 34962})
            blob += vals
            acc.append({"bufferView": len(views) - 1, "componentType": 5126, "count": a["count"], "type": "VEC4"})
            prim["attributes"]["COLOR_0"] = len(acc) - 1
    while len(blob) % 4:
        blob.append(0)
    j["buffers"] = [{"byteLength": len(blob)}]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    pathlib.Path(path).write_bytes(
        struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(blob))
        + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob))


# --- the overlay --------------------------------------------------------------------------------
EDGE = "desert_desert_edge"
D_END, DIVE_RUN, DIVE, EPS = 3.95, 0.35, 0.05, 0.02
MASK_SIZE = 256
# Per LOD: the distances of the rows inside the border and how many columns each has.
ROWS = (((0.25, 0.55, 0.85, 1.2, 1.5, 1.85, 2.2, 2.55, 2.95, D_END - DIVE_RUN, D_END), 26),
        ((0.7, 1.5, 2.2, D_END - DIVE_RUN, D_END), 13), ((1.5, D_END - DIVE_RUN, D_END), 5))


def overlay_lod(name, rows, cols, prev_same, next_same):
    """Edge 0's wedge of the tile from the border to D_END: the 17 ring points at EPS in every LOD,
    rows of evenly spaced points inside. The cap under it is flat, so every tessellation follows it."""
    pts = [(A, float(y)) for y in range(-8, 9)]
    for d in rows:
        x = A - d
        pts += [(x, x * TAN30 * (2.0 * i / cols - 1.0)) for i in range(cols + 1)]
    n = cols + 1
    first = [17 + r * n for r in range(len(rows))]
    loop = list(range(17)) + [f + n - 1 for f in first] + list(range(first[-1] + n - 2, first[-1] - 1, -1)) \
        + [f for f in reversed(first[:-1])]
    v, _, faces, *_ = delaunay_2d_cdt([Vector(p) for p in pts], [], [loop], 1, 1e-6)
    assert len(v) == len(pts), (name, len(v), len(pts))
    verts = []
    for p in v:
        d = A - p.x
        z = EPS - (EPS + DIVE) * min(max((d - (D_END - DIVE_RUN)) / DIVE_RUN, 0.0), 1.0)
        # A tapered side sinks to the cap by its corner ray, where both show the same colour.
        for same, side in ((prev_same, 1), (next_same, -1)):
            gap = (p.x * TAN30 - side * p.y) * math.cos(math.radians(30))
            if not same and d > 1e-4:
                z = min(z, EPS * min(gap / 0.45, 1.0) - 0.003 * max(1.0 - gap / 0.45, 0.0))
        verts.append((p.x, p.y, z))
    mesh = bpy.data.meshes.new(name)
    tri = []
    for f in faces:
        a, b, c = (Vector(verts[i]) for i in f[:3])
        tri.append(list(f) if (b - a).cross(c - a).z > 0 else list(reversed(f)))
    mesh.from_pydata(verts, [], tri)
    mesh.update()
    obj = scene.link(bpy.data.objects.new(name, mesh))
    for p in mesh.polygons:
        p.use_smooth = True
    mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(verts))
    return obj


def build_edge(piece, prev_same, next_same, generator, out):
    """Builds `desert_desert_edge` (both corners go on) or a `_t<prev><next>` variant of it."""
    scene.reset_scene(piece)
    check_means()
    root = scene.empty(piece)
    tapered = not (prev_same and next_same)
    slots = {f"{EDGE}_sand": "sand"} | ({f"{EDGE}_grass": "grass"} if tapered else {})
    mats = [materials.pbr_material(f"{EDGE}_sand", materials.srgb("#e0c391"), 0.9)]
    if tapered:
        mats.append(materials.pbr_material(f"{EDGE}_grass", materials.srgb("#4f7d32"), 0.9))

    def lines_at(x, y):
        return taper_contours(x, y, prev_same, next_same)

    lods, counts = [], []
    y_half = A * TAN30
    for i, (rows, cols) in enumerate(ROWS):
        o = overlay_lod(f"{piece}_lod{i}", rows, cols, prev_same, next_same)
        for m in mats:
            o.data.materials.append(m)
        n = [0, 0]
        for p in o.data.polygons:
            x, y = np.array([p.center.x]), np.array([p.center.y])
            p.material_index = int(tapered and border_distance(x, y)[0] < lines_at(x, y)[1][0])
            n[p.material_index] += 1
        counts.append(n)
        layer = o.data.uv_layers.new(name="UVMap")
        for loop in o.data.loops:
            co = o.data.vertices[loop.vertex_index].co
            layer.data[loop.index].uv = ((co.y + y_half) / (2 * y_half), (co.x - (A - D_END)) / D_END)
        o.parent = root
        lods.append(o)
    tris = [geom.tri_count(o) for o in lods]
    print(f"{piece}: tris per LOD {tris}, faces sand/grass {counts}")
    assert tris[1] <= 0.5 * tris[0] and tris[2] <= 0.15 * tris[0], tris
    assert not tapered or all(c[1] > 0 for c in counts), counts
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    export.add_socket("socket-lane-0", (A, 0.0, 0.0), root, kind="sand", edge=0, offset=0.0)

    c = (np.arange(MASK_SIZE) + 0.5) / MASK_SIZE
    us, vs = np.meshgrid(c, c)
    xs, ys = (A - D_END + vs * D_END).ravel(), ((us * 2 - 1) * y_half).ravel()
    snow, wet = masks_field(border_distance(xs, ys), lines_at(xs, ys))
    bake.make_masks(MASK_SIZE, snow.astype(np.float32), wet.astype(np.float32), 0.0, None,
                    str(out / f"{piece}.masks.png"))
    glb = out / f"{piece}.glb"
    export.export_glb(root, str(glb))
    add_color0(glb, {m: lambda x, y, s=s: slot_color(s, x, y, lines_at(x, y)) for m, s in slots.items()})
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                           device="none", samples=0, marginPx=0,
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE),
                           facesPerSlot=counts, epsM=EPS, depthM=D_END, skipped=True,
                           reason="analytic masks: a flat overlay has no occlusion to bake")
