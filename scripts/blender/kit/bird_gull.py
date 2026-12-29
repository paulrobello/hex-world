"""bird_gull: the harbour's seabird, an adult herring gull (owner GQ1 O1, 2026-12-22). Form from the
owner-approved gull references assets-source/refs/gull: ref-1 (gliding, side profile) and ref-3 (perched
on a bollard, wings folded over the tail) are the modeling references; ref-2 (top-down glide) gives the
wing planform only. Scripted route; the shared builder, frame and map drawing are in _fauna.py
(imported, not edited: its AO distance is overridden here for a bird four times the starling's size),
and the piece's own steps follow bird_goldfinch.py, which cannot be imported (it builds at import).

Real scale: 0.60 m from bill tip to tail tip, 1.40 m wingspan. Faces runtime +z, +y up, pivot at the
body centre on the shoulder hinge line (the boid's simulated position). A heavy rounded body, a round
white head, a stout hooked yellow bill with a red gonys spot, a pale yellow eye, long narrow wings bent
at the wrist and a short square white tail; white head, body and tail, a silver-grey mantle and upper
wing, black outer primaries with white tip spots (mirrors) and a white trailing edge. Feather tips and
separations live in the albedo and normal map, not in geometry (owner, Q6). Close-range
rework (owner BDQ1 O1 and BDQ2 O1, 2026-12-28): a rounder body with no feather rows on it, an arched wing
whose root is sunk into the flank and folds with it, and short pink legs; LOD0 is at most 320 tris.

Motion contract for the boid vertex shader, TEXCOORD_1 (FLOAT VEC2, every LOD), the other birds':
  U = wing weight: 0 on the body and tail, (|x| - HINGE_X) / (TIP_X - HINGE_X) on the wings (0 at the
      shoulder hinge, 1 at the wing tip). Flap: rotate every U > 0 vertex about the hinge line
      (runtime x = +-HINGE_X, y = HINGE_Z, parallel to z) by +-theta.
      Every wing vertex is above 0 (`_fauna_bird.U_MIN` at the root), so none stays behind when it folds.
  V = tail weight: 0 at the tail base, 1 at the tail tip (for a tail pitch about the tail base).
  Legs: (1, 1). Drawn on the perch only; in flight and settling the shader gathers them into the pivot.
Perch: the sweep fold (`fold.mode` "sweep"; the songbirds' fold rolls the wing down instead), so the
long wing lies along the flank with its black tips crossed over the tail as in ref-3. Every U > 0
vertex, in its side's mirrored (outward, up, forward) frame, with v = (|x| - HINGE_X, y - HINGE_Z,
z - F0), goes to x = X - IN v.x + v.y cos t + C v.z sin t, y = Y + RISE v.x + v.y sin t - C v.z cos t,
z = FRONT - K v.x (t = rollDeg): the span folds back along -z (scaled by K, sloping by RISE and closing
in by IN toward the tail, so the black tips cross over it), the chord stands up the flank with the
leading edge low and the white trailing edge along the top (scaled by C, the top leaning in by t), and
the upper surface faces out. The map keeps handedness (determinant K C > 0), so normals take its
cofactor and tangents the map itself. The same numbers ride in the root node's extras (`boid`, a JSON
string); the hinge, fold and feet numbers are this piece's own (crates/hex-play/src/boids.rs `GULL`).
Perched, it stands on its feet, PIVOT_TO_FEET under the pivot."""
import os
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _fauna as fa
import _fauna_bird as fb

PIECE, ATLAS, MASK_SIZE, S = "bird_gull", 512, 128, 1.2
TRI_CEILING = (320, 86, 22)  # the close-range budget (owner BDQ1 O1): every gull slot draws LOD0
# The songbirds' 0.08 m AO reach is a quarter of this bird's body depth.
fa.AO_DIST = 0.25
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"

# Body stations (f, half width, half height, centre z, sides), bill tip to tail base.
BODY = [
    (0.250, 0.0, 0.0, 0.037, 1),
    (0.236, 0.0055, 0.0085, 0.0405, 4),
    (0.201, 0.0125, 0.0155, 0.0515, 6),
    (0.190, 0.0220, 0.0255, 0.0545, 8),
    (0.170, 0.0325, 0.0355, 0.0580, 12),
    (0.143, 0.0345, 0.0385, 0.0550, 12),
    (0.110, 0.0385, 0.0430, 0.0420, 12),
    (0.066, 0.0570, 0.0575, 0.0220, 12),
    (0.010, 0.0690, 0.0670, 0.0095, 14),
    (-0.050, 0.0665, 0.0620, 0.0065, 14),
    (-0.108, 0.0490, 0.0440, 0.0110, 12),
    (-0.152, 0.0300, 0.0210, 0.0175, 8),
    (-0.178, 0.0150, 0.0080, 0.0200, 6),
]
LOD_BODY = {0: BODY,
            1: [(*BODY[i][:4], n) for i, n in ((0, 1), (2, 4), (4, 6), (6, 6), (8, 6), (10, 6), (12, 4))],
            2: [(*BODY[i][:4], n) for i, n in ((0, 1), (4, 4), (8, 4))] + [(-0.178, 0.0, 0.0, 0.020, 1)]}
HINGE_X, HINGE_Z, TIP_X, DIHEDRAL = 0.050, 0.040, 0.700, np.radians(4.0)
# Long and narrow, bent forward at the wrist (a 0.33), the hand swept back to a point (ref-2).
WING0 = [(0.045, 0.060), (0.180, 0.078), (0.330, 0.072), (0.700, -0.070), (0.560, -0.100),
         (0.300, -0.112), (0.045, -0.075)]
# Wing stations per LOD (span a, how far the leading and the trailing edge sit under the dihedral line, the
# crest's rise over the chord). The root is sunk into the flank, gliding and folded; the inner wing is
# arched so that, folded, it rounds over the flank instead of cutting through it.
WING_AT = {0: [(0.045, 0.0372, 0.0197, 0.0178), (0.066, 0.0166, 0.0089, 0.0192), (0.105, -0.0006, 0.0007, 0.0190),
               (0.190, -0.0035, 0.0, 0.0230), (0.330, 0.0, 0.0, 0.014), (0.700, 0.0, 0.0, 0.0)],
           1: [(0.045, 0.034, 0.030, 0.0), (0.140, 0.0, 0.0, 0.0), (0.330, 0.0, 0.0, 0.0), (0.700, 0.0, 0.0, 0.0)],
           2: [(0.045, 0.034, 0.030, 0.0), (0.700, 0.0, 0.0, 0.0)]}
CREST = 0.42  # of the chord, from the leading edge; LOD0 only, the others are flat
TAIL_BASE, TAIL_TIP = -0.165, -0.350
TAIL0 = [(0.022, TAIL_BASE), (0.056, TAIL_TIP + 0.004), (0.0, TAIL_TIP), (-0.056, TAIL_TIP + 0.004),
         (-0.022, TAIL_BASE)]
TAIL = {0: TAIL0, 1: [TAIL0[i] for i in (0, 1, 3, 4)], 2: [(0.0, TAIL_BASE), (0.054, TAIL_TIP), (-0.054, TAIL_TIP)]}
# Sweep fold (see the docstring): span scale K, chord scale C, lean t (degrees), the leading edge's root
# on the flank (X, Y), the chord's pivot F0 (the leading edge at the root), where the folded span starts
# (FRONT), and how far the folded span drops (RISE) and closes in (IN) per metre.
FOLD = {"k": 0.66, "chord": 0.5, "rollDeg": 20.0, "x": 0.070, "y": 0.0, "f0": 0.060, "front": 0.050,
        "rise": -0.057, "in": 0.14}
# Perched on its feet: the pivot stands this far over the perch. The legs are short (owner BDQ2 O1) and
# stand under the pivot; the soles fall away at a slope between the bollard cap's 0.22 and the ridge's 0.
PIVOT_TO_FEET = 0.098
LEGS = {"x0": 0.024, "f0": -0.012, "top": -0.040, "radius": 0.0052, "foot": (0.011, 0.043, 0.017), "slope": 0.10}
PART = {"body": 0, "wing_top": 1, "wing_under": 2, "tail_top": 3, "tail_under": 4, "cap": 5, "legs": 6}
EPS = 0.0025


def body_uv(f, arc):
    return (0.02 + (0.250 - f) * S, 0.02 + arc * S)


def cap_uv(p):
    return (0.86 + (p[0] + 0.024) * S, 0.05 + (p[2] - 0.006) * S)


def wing_uv(a, f, side):
    return (0.02 + (a - 0.045) * S, (0.75 if side > 0 else 0.495) + (f + 0.113) * S)


def tail_uv(x, f, side):
    return (0.60 + (x + 0.058) * S, 0.02 + (-0.163 - f) * S)


def wing_z(a):
    return HINGE_Z + max(a - HINGE_X, 0.0) * np.tan(DIHEDRAL)


def tail_z(f):
    return 0.022 + (f - TAIL_BASE) * 0.04


def mo_body(p):
    return (0.0, 0.0)


def mo_wing(p):
    return (float(np.clip((abs(p[0]) - HINGE_X) / (TIP_X - HINGE_X), fb.U_MIN, 1.0)), 0.0)


def mo_tail(p):
    return (0.0, float(np.clip((TAIL_BASE - p[1]) / (TAIL_BASE - TAIL_TIP), 0.0, 1.0)))


def build(level, mat):
    b = fa.Builder()
    fb.loft(b, LOD_BODY[level], PART["body"], body_uv, mo_body, cap_uv)
    rows = [(a, *le_te(a), wing_z(a) - dl, wing_z(a) - dt, rise) for a, dl, dt, rise in WING_AT[level]]
    for s in (1, -1):
        fb.wing(b, s, rows, CREST if level == 0 else None, (PART["wing_top"], PART["wing_under"]), wing_uv, mo_wing,
                EPS)
    if level == 0:
        fb.legs(b, PART["legs"], feet=PIVOT_TO_FEET, sides=3, uv0=(0.62, 0.29), scale=S, **LEGS)
    fb.tail(b, TAIL[level], TAIL_TIP + 0.005, tail_z, (PART["tail_top"], PART["tail_under"]), tail_uv, mo_tail, EPS)
    return b.finish(f"{PIECE}_lod{level}", mat)


C = {k: fa.hexc(v) for k, v in {
    "white": "#f3f3f0", "white_shade": "#e3e5e6", "grey": "#aab6c2", "grey_dark": "#97a3b0",
    "black": "#1d1d21", "edge": "#3a3b40", "under": "#e6e8ea", "under_grey": "#c5ccd3",
    "under_black": "#45464c", "bill": "#e8bf34", "bill_tip": "#f0d57a", "red": "#cf2f28",
    "iris": "#efe08a", "pupil": "#0d0d0f", "ring": "#d9822e",
    "leg": "#d98b98", "web": "#cb7886"}.items()}
ST = np.array(sorted(BODY[1:], key=lambda s: s[0]))


def le_te(a):
    """Leading and trailing edge f of the LOD0 wing at span a."""
    le = np.interp(a, [p[0] for p in WING0[:4]], [p[1] for p in WING0[:4]])
    te = np.interp(a, [p[0] for p in WING0[3:][::-1]], [p[1] for p in WING0[3:][::-1]])
    return le, te


def feathers(coord, spacing, lo=0.0):
    """Feather index and position across it (0..1) for a coordinate measured in metres."""
    k = np.floor((coord - lo) / spacing)
    return k, (coord - lo) / spacing - k


def band(lo0, lo1, hi1, hi0, x):
    """1 between lo1 and hi1, easing to 0 at lo0 and hi0."""
    return fa.smoothstep(lo0, lo1, x) * fa.smoothstep(hi0, hi1, x)


def paint(P, part, variant):
    x, f, z = P[:, 0], P[:, 1], P[:, 2]
    n = len(P)
    rgb = np.zeros((n, 3), np.float32)
    rough = np.full(n, 0.8, np.float32)
    height = np.zeros(n, np.float32)
    # Body: white, the silver-grey mantle on the back between the wings (ref-1), a faint grey wash low
    # on the flanks so the white body keeps its form under the noon sun.
    zc = np.interp(f, ST[:, 0], ST[:, 3])
    hh = np.maximum(np.interp(f, ST[:, 0], ST[:, 2]), 1e-4)
    v = np.clip((z - zc) / hh, -1.5, 1.5)
    col = fa.mix(C["white_shade"], C["white"], fa.smoothstep(-0.8, -0.3, v))
    mantle = fa.smoothstep(0.38, 0.62, v) * band(-0.17, -0.13, 0.07, 0.11, f)
    col = fa.mix(col, C["grey"], mantle)
    # Bill: yellow, paler at the hooked tip, the red gonys spot low near the tip.
    bill = f > 0.199
    col[bill] = fa.mix(C["bill"], C["bill_tip"], fa.smoothstep(0.236, 0.248, f[bill]))
    gonys = bill & (np.hypot((f - 0.229) / 0.006, np.maximum(zc - z, 0.0) / 0.009 - 0.55) < 1.0) & (z < zc)
    col[gonys] = C["red"]
    # Eye: pale yellow iris, black pupil, a thin orange orbital ring.
    d = np.hypot(f - 0.181, z - 0.066)
    side = np.abs(x) > 0.012
    ring = side & (d < 0.0068)
    iris = side & (d < 0.0055)
    texel = 1.0 / (S * ATLAS)
    for r, c in ((0.0068, "ring"), (0.0055, "iris"), (0.0024, "pupil")):
        col = fa.mix(col, C[c], fb.disc(d, r, texel) * side)
    body = part == PART["body"]
    rgb[body] = col[body]
    height[body] = np.where(ring, 0.0008 * np.clip(1 - (d / 0.0068) ** 2, 0, 1), 0.0)[body]
    rough[body & bill] = 0.45
    rough[body & iris] = 0.15
    # Upper wing: silver-grey, the outer primaries black (reaching further in along the trailing edge,
    # ref-1/ref-2), a white spot at the tip of each outer primary and a white trailing edge on the arm.
    a = np.abs(x)
    le, te = le_te(a)
    c = np.clip((f - te) / np.maximum(le - te, 1e-4), 0, 1)  # 0 trailing edge, 1 leading edge
    prim = a > 0.33
    k, t = feathers(np.where(prim, a + (le - f) * 0.6, a), np.where(prim, 0.042, 0.034))
    tip = fa.smoothstep(0.22, 0.0, c)
    sep = np.clip(np.minimum(t, 1 - t) / (0.08 + 0.25 * tip), 0, 1)
    black = fa.smoothstep(0.0, 0.025, a - (0.615 - 0.14 * (1 - c)))
    wcol = fa.mix(C["grey_dark"], C["grey"], 0.55 + 0.45 * sep)
    ck, ct = feathers(f + a * 0.3, 0.016)
    cov = C["grey"] * (0.98 + 0.04 * np.sin(np.pi * ct))[:, None]
    wcol = fa.mix(wcol, cov, fa.smoothstep(0.55, 0.68, c))
    wcol = fa.mix(wcol, C["black"] * (0.85 + 0.15 * sep)[:, None], black)
    mirror = fa.smoothstep(0.16, 0.07, c) * fa.smoothstep(0.58, 0.62, a) * fa.smoothstep(0.35, 0.6, sep)
    wcol = fa.mix(wcol, C["white"], mirror * black)
    trail = fa.smoothstep(0.075, 0.035, c) * fa.smoothstep(0.56, 0.48, a)
    wcol = fa.mix(wcol, C["white"], trail)
    wcol = fa.mix(wcol, C["grey"], fa.smoothstep(0.075, 0.055, a))
    wh = 0.0003 * sep * (1 - fa.smoothstep(0.55, 0.68, c)) + 0.00015 * np.sin(np.pi * ct) * fa.smoothstep(0.55, 0.68, c)
    # Under wing: white, pale grey flight feathers, the black tips seen through.
    flight = fa.smoothstep(0.6, 0.45, c)
    wund = fa.mix(C["under"], C["under_grey"], flight * (0.6 + 0.4 * sep))
    wund = fa.mix(wund, C["under_black"], black * fa.smoothstep(0.0, 0.03, a - 0.6 + 0.12 * (1 - c)))
    wund = fa.mix(wund, C["white"], mirror * black)
    wt, wu = part == PART["wing_top"], part == PART["wing_under"]
    rgb[wt], rgb[wu] = wcol[wt], wund[wu]
    height[wt], height[wu] = wh[wt], (0.0002 * sep * flight)[wu]
    rough[wt | wu] = 0.72
    # Tail: white, square-cut, its feathers fanned along f.
    tk, tt = feathers(x + 0.06, 0.012)
    tsep = np.clip(np.minimum(tt, 1 - tt) / 0.12, 0, 1)
    tcol = fa.mix(C["white_shade"], C["white"], 0.4 + 0.6 * tsep)
    tp = (part == PART["tail_top"]) | (part == PART["tail_under"])
    rgb[tp] = tcol[tp]
    height[tp] = (0.0002 * tsep)[tp]
    rgb[part == PART["cap"]] = C["white_shade"]
    # Legs: pink, the webs a little darker than the shins (ref-3).
    leg = part == PART["legs"]
    rgb[leg] = fa.mix(C["web"], C["leg"], fa.smoothstep(-PIVOT_TO_FEET, -PIVOT_TO_FEET + 0.012, z))[leg]
    rough[leg] = 0.6
    return {"rgb": np.clip(rgb, 0, 1), "rough": rough, "metal": np.zeros(n, np.float32), "height": height,
            "px_per_m": S * ATLAS}


def hooks(part):
    top = np.isin(part, [PART["body"], PART["wing_top"], PART["tail_top"]])
    return np.where(top, 0.2, 0.05).astype(np.float32), np.full(len(part), 0.3, np.float32)


def uv_bounds(obj):
    """UV0 bounds per part on LOD0, so overlapping islands fail the build, not the look."""
    me = obj.data
    uvd = me.uv_layers["UVMap"].data
    parts = me.attributes["part"].data
    box = {}
    for poly in me.polygons:
        p = parts[poly.index].value
        uvs = np.array([uvd[li].uv[:] for li in poly.loop_indices])
        if p == PART["body"] and uvs[:, 0].min() >= 0.84:
            p = PART["cap"]  # the loft maps its end cap (body part) by cap_uv
        lo, hi = box.get(p, (np.full(2, 9.0), np.full(2, -9.0)))
        box[p] = (np.minimum(lo, uvs.min(0)), np.maximum(hi, uvs.max(0)))
    return box


mat = fa.setup(PIECE)
lods = [build(i, mat) for i in range(3)]
boxes = uv_bounds(lods[0])
names = {v: k for k, v in PART.items()}
for p, (lo, hi) in sorted(boxes.items()):
    print(f"{PIECE}: uv {names[p]} u {lo[0]:.3f}..{hi[0]:.3f} v {lo[1]:.3f}..{hi[1]:.3f}")
    assert lo.min() >= 0.0 and hi.max() <= 1.0, (names[p], lo, hi)
# Shared islands (both wings, both tail sides) are intended; distinct parts must not overlap, except
# the two tail sides, which share one island.
islands = {"body": [0], "wing_top": [1], "wing_under": [2], "tail": [3, 4], "cap": [5], "legs": [6]}
rects = {k: (np.min([boxes[p][0] for p in v], 0), np.max([boxes[p][1] for p in v], 0)) for k, v in islands.items()}
for i, (ka, (la, ha)) in enumerate(rects.items()):
    for kb, (lb, hb) in list(rects.items())[i + 1:]:
        assert (ha <= lb).any() or (hb <= la).any(), f"{PIECE}: UV islands {ka} and {kb} overlap"
texel = fa.density(lods[0], ATLAS)
for o in lods[1:]:
    o.hide_render = True
fa.bake_ao = fb.bake_ao([PART["body"], PART["tail_top"], PART["tail_under"], PART["cap"]])
stats = fa.paint_maps(lods[0], ATLAS, paint, [(0, None)], out, PIECE, skip_bake, MASK_SIZE, hooks)
for o in lods[1:]:
    o.hide_render = False
EXTRAS = {
    "form": "bird", "species": "herring gull", "refs": "gull",
    "frame": "runtime +z forward, +y up; pivot at the body centre on the shoulder hinge line",
    "realLengthM": 0.60, "realSpanM": 1.40, "pivotToFeetM": PIVOT_TO_FEET,
    "tc1": {"u": "wing weight: 0 body and tail, (|x| - hingeX) / (tipX - hingeX) on the wings, above 0 at the root",
            "legs": "u = v = 1: drawn perched, gathered into the pivot otherwise",
            "v": f"tail weight: 0 at the tail base (z = {TAIL_BASE}), 1 at the tail tip (z = {TAIL_TIP})"},
    "hinge": {"x": HINGE_X, "y": HINGE_Z, "tipX": TIP_X, "tailBaseZ": TAIL_BASE, "tailTipZ": TAIL_TIP},
    "flap": "U > 0: rotate (|x| - hingeX, y - hingeY) about the hinge line by sign(x) * theta",
    "fold": {"mode": "sweep", "back": 0.0, **FOLD,
             "rule": "U > 0, mirrored frame, v = (|x| - hingeX, y - hingeY, z - f0): "
                     "x = side * (x - in v.x + v.y cos t + chord v.z sin t), "
                     "y = y + rise v.x + v.y sin t - chord v.z cos t, z = front - k v.x (t = rollDeg)"},
}
tris = fa.export_piece(PIECE, lods, out, __file__, EXTRAS, texel, ATLAS, MASK_SIZE, stats, skip_bake)
assert all(t <= c for t, c in zip(tris, TRI_CEILING)), (tris, TRI_CEILING)
