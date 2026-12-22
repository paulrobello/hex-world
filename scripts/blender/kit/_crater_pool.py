"""_crater_pool: the crater's pool variant (P6, owner CR5 O1 2026-12-21: ref-2's floor pool as an
engine water kind; refs approved PQ16: assets-source/refs/crater/ref-2.jpg).

The approved crater bowl (`_crater`, driven unchanged through its module globals, as `_crater` drives
`_massif`) with a still pool basin on its floor. The engine draws the water (`WaterKind::Pool`,
water contract §3c); this piece is only its bed, and the bed must match the analytic profile the
engine reads from `data/tiles/crater_pool.ron`'s `pool` block (`hex_play::water::tiles::still_pool_height`):

- q = distance from the pool centre, WL the waterline, R its radius, DEPTH the water at the centre:
  `bed(q) = WL - DEPTH (1 - (q/R)^2)` for q <= R, then the bank `WL + K (q - R)` with `K = 2 DEPTH / R`
  (the dish's slope at the waterline, so the shore has no crease and the water meets a slope, never
  a flat that z-fights).
- Past the bank the ground is the crater's floor, held at least LIP over the water (a smooth max), so
  no hollow of the floor's ripple holds a second puddle; the bank and the floor meet in a smooth min.
  Within R + SHORE_EXACT of the centre the bed is the profile exactly (the kit gate holds LOD0 to it).
- The floor sits higher than the dry crater's (`D`), so the basin's deepest point stays above
  `_crater.ZMIN + 0.4` (the base gate reads the lowest vertex as the skirt bottom).
- The basin and its wet margin take the scree slot (granite gravel, a unique bake, no runtime grass
  and no scatter under the water)."""
import json
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _crater as C
import _massif as M

# The pool (Blender XY metres, heights over the tile level): centre, waterline radius, waterline,
# depth at the centre. Runtime (x, z) of the centre is (X, -Y). Mirrored in data/tiles/crater_pool.ron.
POOL = dict(X=0.0, Y=0.3, R=3.8, WL=-3.0, DEPTH=0.5)
# The floor round the bank stands at least this far over the water (m); the smooth max and min blend
# over BLEND m; the profile is exact out to R + SHORE_EXACT.
LIP = 0.2
BLEND = 0.08
SHORE_EXACT = 0.3
# The wet margin above the waterline that takes the scree slot (m).
WET = 0.2
# The bowl floor under the meadow (m): 3.42 on the dry crater; raised so the basin fits above ZMIN.
FLOOR_D = 2.7

# The dry crater's bowl, before this file replaces it: the form below has no POOL, so `_crater`'s own
# basin (`pool_bowl`) is 0 and this is the plain bowl.
C.FORMS["crater_pool"] = dict(D=FLOOR_D, POOL=None)
_dry_grass = C.crater_grass
_dry_classify = C.classify


def pool_q(x, y):
    """Distance (m) from the pool centre."""
    return np.hypot(np.asarray(x, float) - POOL["X"], np.asarray(y, float) - POOL["Y"])


def profile(q):
    """The engine's analytic bed (`still_pool_height`): the dish to the waterline, then the bank."""
    q = np.asarray(q, float)
    r, wl, d = POOL["R"], POOL["WL"], POOL["DEPTH"]
    k = 2.0 * d / r
    return np.where(q <= r, wl - d * (1.0 - (q / r) ** 2), wl + k * (q - r))


def smin(a, b, k):
    return -M.smax(-a, -b, k)


def pool_grass(x, y):
    """The crater bowl with the basin: the floor held LIP over the water near the pool, cut by the
    bank, which past BANK_OUT eases up to BANK_SLOPE over BANK_EASE so it leaves the rest of the
    bowl without a slope the walker refuses (its limit is gradient 2)."""
    q = pool_q(x, y)
    dry = _dry_grass(x, y)
    held = M.smax(dry, np.full(np.shape(q), POOL["WL"] + LIP), BLEND)
    near = 1.0 - M.sstep(POOL["R"] + 2.0, POOL["R"] + 3.5, q)
    floor = dry + (held - dry) * near
    t = np.maximum(q - POOL["R"] - BANK_OUT, 0.0)
    ease = np.where(t < BANK_EASE, t * t / (2.0 * BANK_EASE), t - BANK_EASE / 2.0)
    bank = profile(q) + BANK_SLOPE * ease
    return smin(floor, bank, BLEND)


# Past this far beyond the waterline (m) the bank steepens by BANK_SLOPE over BANK_EASE m, out of
# the floor's way.
BANK_OUT = 1.0
BANK_EASE = 0.6
BANK_SLOPE = 1.0


def pool_classify(x, y):
    """`_crater`'s classes, with the basin and its wet margin as scree."""
    cls = _dry_classify(x, y)
    wet = (M.height(x, y) < POOL["WL"] + WET) & (pool_q(x, y) < POOL["R"] + 1.5)
    return np.where(wet, "scree", cls)


_dry_fan_lift = C.fan_lift


def pool_fan_lift(x, y):
    """The ledges' gravel aprons, faded out before they reach the basin's bank (an apron runs 3.6 m
    down the slope, into the pool on the dry crater's layout)."""
    return _dry_fan_lift(x, y) * M.sstep(POOL["R"] + 0.6, POOL["R"] + 1.6, pool_q(x, y))


C.crater_grass = pool_grass
C.classify = pool_classify
C.fan_lift = pool_fan_lift


# The bed under the water bakes teal (owner CPQ1 b, 2026-12-22: ref-2's pool reads clear teal over its
# bed, and the engine's clear water shows the bed's colour): the scree class there, multiplied by
# WET_TINT (linear RGB) and smoothed to WET_ROUGH, both eased in over WET_EASE m below the waterline so
# the wet line sits at the water's edge. WET_TINT takes the scree's mean (linear 0.32, 0.30, 0.27) to
# about sRGB (80, 135, 145), hue 189: bluer than ref-2's on-screen 181, because the river water's
# absorption pulls the bed toward green.
WET_TINT = (0.26, 0.80, 1.0)
WET_ROUGH = 0.55
WET_EASE = 0.12


def wet_bed(x, y):
    """1 on the bed under the water, 0 above the waterline."""
    return M.sstep(POOL["WL"] + 0.02, POOL["WL"] - WET_EASE, M.height(x, y)) * (pool_q(x, y) < POOL["R"] + 1.0)


def pool_ground_high_poly(mat):
    """`_massif.ground_high_poly`, with the basin baked as scree (the ledges' aprons are faded out
    there, which would leave it the shader's grass) and a `wet` attribute for the bed under water."""
    obj = _ORIG_GROUND_HIGH(mat)
    me = obj.data
    co = np.empty(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    wet = wet_bed(co[:, 0], co[:, 1]).astype(np.float32)
    basin = ((pool_classify(co[:, 0], co[:, 1]) == "scree") & (pool_q(co[:, 0], co[:, 1]) < POOL["R"] + 1.5))
    scree = np.empty(len(co), np.float32)
    me.attributes["scree"].data.foreach_get("value", scree)
    me.attributes["scree"].data.foreach_set("value", np.maximum(scree, basin.astype(np.float32)))
    a = me.attributes.new("wet", "FLOAT", "POINT")
    a.data.foreach_set("value", wet)
    return obj


def pool_granite_shader(name):
    """The crater's granite, tinted teal and smoothed where the `wet` attribute marks the bed under the
    pool (the rock's high poly carries no `wet`, which reads 0)."""
    m = _crater_granite_shader(name)
    nt = m.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    wet = nt.nodes.new("ShaderNodeAttribute")
    wet.attribute_name = "wet"
    for socket, value in (("Base Color", None), ("Roughness", WET_ROUGH)):
        src = bsdf.inputs[socket].links[0].from_socket
        mix = nt.nodes.new("ShaderNodeMix")
        if value is None:
            mix.data_type = "RGBA"
            dark = nt.nodes.new("ShaderNodeMix")
            dark.data_type = "RGBA"
            dark.blend_type = "MULTIPLY"
            dark.inputs["Factor"].default_value = 1.0
            nt.links.new(src, dark.inputs["A"])
            dark.inputs["B"].default_value = (*WET_TINT, 1.0)
            nt.links.new(src, mix.inputs["A"])
            nt.links.new(dark.outputs["Result"], mix.inputs["B"])
            out = mix.outputs["Result"]
        else:
            mix.data_type = "FLOAT"
            nt.links.new(src, mix.inputs[2])
            mix.inputs[3].default_value = value
            out = mix.outputs[0]
        nt.links.new(wet.outputs["Fac"], mix.inputs["Factor"])
        nt.links.new(out, bsdf.inputs[socket])
    return m


_ORIG_GROUND_HIGH = M.ground_high_poly


def check():
    """The invariants the engine's profile depends on: exact within R + SHORE_EXACT, dry (over the
    waterline) everywhere else in the hex, the deepest point the centre."""
    g = np.linspace(-14.0, 14.0, 561)
    X, Y = np.meshgrid(g, g)
    inside = C._hills.hex_dist(X, Y) > 0.0
    q = pool_q(X, Y)
    h = M.height(X, Y)
    near = inside & (q <= POOL["R"] + SHORE_EXACT)
    err = float(np.abs(h[near] - profile(q[near])).max())
    assert err < 1e-6, f"crater_pool: the bed leaves the profile by {err:.4f} m within the shore"
    dry = inside & (q > POOL["R"])
    low = float(h[dry].min())
    assert low > POOL["WL"], f"crater_pool: ground at {low:.3f} m under the waterline off the pool"
    print(f"crater_pool: pool waterline {POOL['WL']} m, radius {POOL['R']} m, bed min "
          f"{float(h[inside].min()):.3f} m, lowest dry ground {low:.3f} m")


def build(out, generator):
    """`_crater.build` for the pool variant, then the pool written to its bake report."""
    C.configure("crater_pool")
    global _crater_granite_shader
    _crater_granite_shader = M.granite_shader
    M.granite_shader = pool_granite_shader
    M.ground_high_poly = pool_ground_high_poly
    check()
    M.build(out, generator)
    rep_path = pathlib.Path(out) / "export-report.json"
    rep = json.loads(rep_path.read_text())
    rep["budgetClass"] = "piece"
    rep_path.write_text(json.dumps(rep, indent=2, sort_keys=True) + "\n")
    bake_path = pathlib.Path(out) / "bake-report.json"
    b = json.loads(bake_path.read_text())
    b["poolWaterlineM"] = POOL["WL"]
    b["pool"] = {"centreRuntimeXZ": [POOL["X"], -POOL["Y"]], "radiusM": POOL["R"], "depthM": POOL["DEPTH"],
                 "lipM": LIP, "shoreExactM": SHORE_EXACT, "floorD": FLOOR_D}
    bake_path.write_text(json.dumps(b, indent=2, sort_keys=True) + "\n")
