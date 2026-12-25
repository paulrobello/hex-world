"""Shared geometry and colour of the tundra ground: tundra_base, the tundra_tundra_edge family and the
old-snow patches. The scheme is the desert's (`_desert_ground.py`, whose helpers it reuses through its
module globals): one target colour `field` painted by COLOR_0 on both sets, a level outer band, contours
alike at all six corner rays, and one overlay for every edge with a variant per open corner.

What differs: the rim is narrower (FLAT 3.2 m, not 4), because the level band beside a seam carries no
relief, tone, snow or props, and a wide one shows the hexagons as empty strips. And old snow is not in
the base: it is runtime scatter (`tundra_snow*`) lying in the PANS, so no two tiles repeat it."""
import json
import math

import numpy as np

import _desert_ground as D
from lib import bake, collider, export, geom, materials, scene, uv

A, REPO = D.A, D.REPO
smooth, border_distance = D.smooth, D.border_distance
FLAT = 3.2  # the cap is level this far inside the border

# Distances from the border (m): grass to RIM, grass turning to dull olive over BAND, olive to moss over
# FADE. WOBBLE scales the desert's waves on them (`grass::Rim::TUNDRA` holds the same four).
RIM, BAND, FADE, WOBBLE = 0.90, 1.00, 0.50, 0.75
D.RIM, D.BAND, D.FADE = RIM, BAND, FADE
D.D_END = 3.15  # the overlay's reach

GRASS_MEAN = D.GRASS_MEAN
MOSS_MEAN = np.array([0.1719, 0.1397, 0.0521])  # `mat_moss.py` albedoMeanLinear, checked by `check_means`
OLIVE = np.array([0.128, 0.142, 0.036])  # where the sets change
# Manifest colours of the slots that carry COLOR_0 (at most 1): each times its set's mean has to reach
# the brightest colour the slot ever shows.
EDGE_TINT = np.array([2.1, 1.2, 2.1])
MOSS_TINT = np.array([1.0, 1.55, 1.0])

SNOW_MOSS, WET_MOSS = 1.0, 0.6  # full snow in winter, as the meadow; moss darkens in rain as grass does


def contours(phi):
    """(rim, change, moss): where the grass ends, the sets change and the open moss starts (m)."""
    w = WOBBLE * D.window(phi)
    rim = RIM + w * (0.34 * np.sin(5 * phi + 1.3) + 0.20 * np.sin(11 * phi + 0.4) + 0.12 * np.sin(23 * phi + 2.1))
    change = rim + BAND + 0.2 * w * np.sin(7 * phi + 0.7)
    return rim, change, change + FADE


# --- the relief ---------------------------------------------------------------------------------
# (centre x, y, half length, half width, yaw deg, height): hummocks no higher than a person's knee.
HUMMOCKS = ((-0.4, -0.6, 3.1, 2.1, 58.0, 0.46), (2.2, 2.6, 2.6, 2.0, -30.0, 0.34), (1.9, 7.9, 2.9, 1.9, 5.0, 0.36),
            (-3.0, 8.0, 2.2, 1.8, 10.0, 0.26), (-9.3, -1.9, 2.0, 2.6, 12.0, 0.34), (-5.0, -2.7, 2.6, 1.7, -28.0, 0.40),
            (-2.6, -8.3, 2.7, 1.8, 15.0, 0.38), (8.7, -3.1, 1.9, 2.7, 25.0, 0.36), (6.6, 0.4, 2.5, 1.6, 20.0, 0.28),
            (9.3, 2.9, 1.7, 2.0, 0.0, 0.22))
# Shallow hollows between them (centre x, y, level radius): old snow lies here, the two wide ones taking
# the large patches (`_tundra_snow.py`).
PANS = ((-5.5, 3.0, 3.55), (2.9, -5.1, 3.55), (5.8, 4.7, 1.75), (-5.1, -5.9, 1.7), (0.6, 5.0, 1.65))
PAN_DEPTH, PAN_RISE, LIFT_RUN = 0.09, 1.8, 1.2


def relief(x, y):
    """Hummocks and hollows: 0 over the outer FLAT metres."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    z = np.zeros_like(x + y)
    for cx, cy, a, b, yaw, h in HUMMOCKS:
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        u, v = ((x - cx) * c + (y - cy) * s) / a, (-(x - cx) * s + (y - cy) * c) / b
        r2 = np.clip(u * u + v * v + 0.10 * np.sin(3.0 * u + cx) * v, 0.0, 1.0)
        z = np.hypot(z, h * (1.0 - r2) ** 1.6)
    for px, py, r in PANS:
        # Level inside `r`, then an uneven climb out, so a hollow is not a dish.
        a = np.arctan2(y - py, x - px)
        k = smooth(r, r + PAN_RISE * (1.0 + 0.32 * np.sin(2 * a + px) + 0.18 * np.sin(3 * a + py)), np.hypot(x - px, y - py))
        z = z * k - PAN_DEPTH * (1.0 - k)
    return z * smooth(FLAT, FLAT + LIFT_RUN, border_distance(x, y))


def slope(x, y, e=1e-3):
    return (float(relief(x + e, y) - relief(x - e, y)) / (2 * e), float(relief(x, y + e) - relief(x, y - e)) / (2 * e))


# --- the colour field ---------------------------------------------------------------------------
def field(d, rim, change, moss):
    """(target linear colour, grass detail, moss detail, mossiness 0..1) at distance d."""
    a, b = smooth(rim, change, d), smooth(change, moss, d)
    col = GRASS_MEAN + (OLIVE - GRASS_MEAN) * a[..., None]
    col = col + (MOSS_MEAN - col) * b[..., None]
    return col, 1.0 - a, b, 0.5 * (a + b)


def slot_color(slot, x, y, lines):
    """COLOR_0 (n, 4) of a slot's vertices; `lines` are the contours at them."""
    col, grass_a, moss_a, _ = field(border_distance(x, y), *lines)
    if slot == "grass":
        return np.concatenate([np.minimum(col / (EDGE_TINT * GRASS_MEAN), 1.0), grass_a[:, None]], 1)
    return np.concatenate([np.minimum(col / (MOSS_TINT * MOSS_MEAN), 1.0), moss_a[:, None]], 1)


def masks_field(d, lines):
    """(snow, wetness): the meadow's plain ground on the rim, moss inside."""
    s = field(d, *lines)[3]
    return 1.0 + (SNOW_MOSS - 1.0) * s, 0.6 + (WET_MOSS - 0.6) * s


def check_means():
    """The moss mean this file and the shader's detail fade rest on is the committed set's."""
    rep = json.loads((REPO / "assets-source/kit/materials/moss/bake-report.json").read_text())
    got = np.array(rep["stats"]["albedoMeanLinear"])
    assert np.abs(got - MOSS_MEAN).max() < 0.002, f"MOSS_MEAN {MOSS_MEAN} is not mat_moss.py's {got}"


# --- the overlay --------------------------------------------------------------------------------
EDGE = "tundra_tundra_edge"
MASK_SIZE = 256
FLAT_END = D.D_END - D.DIVE_RUN
ROWS = (((0.22, 0.45, 0.7, 0.95, 1.2, 1.5, 1.8, 2.1, 2.45, FLAT_END, D.D_END), 26),
        ((0.6, 1.2, 1.8, FLAT_END, D.D_END), 13), ((1.2, FLAT_END, D.D_END), 7))


def build_edge(piece, prev_same, next_same, generator, out):
    """Builds `tundra_tundra_edge` (both corners go on) or a `_t<prev><next>` variant of it, as
    `_desert_ground.build_edge` does with the tundra's colours."""
    scene.reset_scene(piece)
    check_means()
    root = scene.empty(piece)
    tapered = not (prev_same and next_same)
    slots = {f"{EDGE}_moss": "moss"} | ({f"{EDGE}_grass": "grass"} if tapered else {})
    mats = [materials.pbr_material(f"{EDGE}_moss", materials.srgb("#80703f"), 0.9)]
    if tapered:
        mats.append(materials.pbr_material(f"{EDGE}_grass", materials.srgb("#4f7d32"), 0.9))

    def lines_at(x, y):
        return D.taper_contours(x, y, prev_same, next_same)

    lods, counts = [], []
    y_half = A * D.TAN30
    for i, (rows, cols) in enumerate(ROWS):
        o = D.overlay_lod(f"{piece}_lod{i}", rows, cols, prev_same, next_same)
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
            layer.data[loop.index].uv = ((co.y + y_half) / (2 * y_half), (co.x - (A - D.D_END)) / D.D_END)
        o.parent = root
        lods.append(o)
    tris = [geom.tri_count(o) for o in lods]
    print(f"{piece}: tris per LOD {tris}, faces moss/grass {counts}")
    assert tris[1] <= 0.5 * tris[0] and tris[2] <= 0.15 * tris[0], tris
    assert not tapered or all(c[1] > 0 for c in counts), counts
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    export.add_socket("socket-lane-0", (A, 0.0, 0.0), root, kind="snow", edge=0, offset=0.0)

    c = (np.arange(MASK_SIZE) + 0.5) / MASK_SIZE
    us, vs = np.meshgrid(c, c)
    xs, ys = (A - D.D_END + vs * D.D_END).ravel(), ((us * 2 - 1) * y_half).ravel()
    snow, wet = masks_field(border_distance(xs, ys), lines_at(xs, ys))
    bake.make_masks(MASK_SIZE, snow.astype(np.float32), wet.astype(np.float32), 0.0, None,
                    str(out / f"{piece}.masks.png"))
    glb = out / f"{piece}.glb"
    export.export_glb(root, str(glb))
    D.add_color0(glb, {m: lambda x, y, s=s: slot_color(s, x, y, lines_at(x, y)) for m, s in slots.items()})
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                           device="none", samples=0, marginPx=0,
                           channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE),
                           facesPerSlot=counts, epsM=D.EPS, depthM=D.D_END, skipped=True,
                           reason="analytic masks: a flat overlay has no occlusion to bake")
