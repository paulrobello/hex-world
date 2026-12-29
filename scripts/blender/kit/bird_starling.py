"""bird_starling: a starling-sized songbird boid in flight (owner-approved references
assets-source/refs/birds ref-1, gliding in profile, and ref-3, roosting on an oak branch; ref-2 is flock
layout only). Scripted route; the shared builder, frame and map drawing are in _fauna.py.

Real scale: 0.197 m from beak tip to tail tip, 0.40 m wingspan. Faces runtime +z, +y up, pivot at the
body centre on the shoulder hinge line (the boid's simulated position). Glide pose: wings spread with
6 degrees of dihedral. Slate-blue head, back and coverts, rufous breast, cream belly, charcoal flight
and tail feathers; the feather tips and separations live in the albedo and normal map, not in
geometry (owner, Q6). Close-range rework (owner BDQ1 O1, 2026-12-28): a rounder body with no
feather rows on it and an arched wing whose root is sunk into the flank and folds with it; LOD0 is at most
320 tris.

Motion contract for the boid vertex shader, TEXCOORD_1 (FLOAT VEC2, every LOD):
  U = wing weight: 0 on the body and tail, (|x| - HINGE_X) / (TIP_X - HINGE_X) on the wings (0 at the
      shoulder hinge, 1 at the wing tip). Flap: rotate every U > 0 vertex about the hinge line
      (runtime x = +-HINGE_X, y = HINGE_Z, parallel to z) by +-theta. Perch: scale its offset from the
      hinge line in the x-y plane by FOLD_K, flap it by FOLD_ROLL (down, so the wing lies along the
      upper flank with its coverts forward and flight feathers back, as in ref-3) and move it back by
      FOLD_BACK * U along -z.
      Every wing vertex is above 0 (`_fauna_bird.U_MIN` at the root), so none stays behind when it folds.
  V = tail weight: 0 at the tail base, 1 at the tail tip (for a tail pitch about the tail base).
The same numbers ride in the root node's extras (`boid`, a JSON string)."""
import os
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _fauna as fa
import _fauna_bird as fb

PIECE, ATLAS, MASK_SIZE, S = "bird_starling", 512, 128, 3.6
TRI_CEILING = (320, 86, 22)  # the close-range budget (owner BDQ1 O1): every slot draws LOD0
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"

# Body stations (f, half width, half height, centre z, sides), beak tip to tail base.
BODY = [
    (0.0850, 0.0000, 0.0000, 0.0120, 1),
    (0.0790, 0.0024, 0.0025, 0.0123, 4),
    (0.0685, 0.0052, 0.0053, 0.0131, 6),
    (0.0650, 0.0088, 0.0088, 0.0145, 8),
    (0.0595, 0.0136, 0.0136, 0.0160, 12),
    (0.0480, 0.0179, 0.0181, 0.0168, 12),
    (0.0370, 0.0181, 0.0191, 0.0140, 12),
    (0.0250, 0.0212, 0.0228, 0.0074, 12),
    (0.0110, 0.0249, 0.0270, 0.0012, 14),
    (-0.0080, 0.0249, 0.0260, -0.0018, 14),
    (-0.0290, 0.0203, 0.0203, 0.0004, 12),
    (-0.0450, 0.0129, 0.0121, 0.0042, 8),
    (-0.0540, 0.0078, 0.0066, 0.0062, 6),
]
LOD_BODY = {0: BODY,
            1: [(*BODY[i][:4], n) for i, n in ((0, 1), (2, 4), (4, 6), (6, 6), (8, 6), (10, 6), (12, 4))],
            2: [(*BODY[i][:4], n) for i, n in ((0, 1), (4, 4), (8, 4))] + [(-0.054, 0.0, 0.0, 0.0062, 1)]}
HINGE_X, HINGE_Z, TIP_X, DIHEDRAL = 0.020, 0.014, 0.200, np.radians(6.0)
WING0 = [(0.016, 0.020), (0.075, 0.026), (0.140, 0.008), (0.200, -0.036), (0.150, -0.060),
         (0.085, -0.052), (0.016, -0.030)]
# Wing stations per LOD (span a, how far the leading and the trailing edge sit under the dihedral line, the
# crest's rise over the chord). The root is sunk into the flank, gliding and folded; the inner wing is
# arched, so folded it rounds over the flank.
WING_AT = {0: [(0.016, 0.014, 0.012, 0.0), (0.030, 0.0, 0.0, 0.0046), (0.075, 0.0, 0.0, 0.0066),
               (0.120, 0.0, 0.0, 0.0050), (0.150, 0.0, 0.0, 0.0034), (0.200, 0.0, 0.0, 0.0)],
           1: [(0.016, 0.014, 0.012, 0.0), (0.075, 0.0, 0.0, 0.0), (0.150, 0.0, 0.0, 0.0), (0.200, 0.0, 0.0, 0.0)],
           2: [(0.016, 0.014, 0.012, 0.0), (0.200, 0.0, 0.0, 0.0)]}
CREST = 0.42  # of the chord, from the leading edge; LOD0 only, the others are flat
TAIL_BASE, TAIL_TIP = -0.046, -0.112
TAIL0 = [(0.009, TAIL_BASE), (0.026, TAIL_TIP), (0.0, -0.106), (-0.026, TAIL_TIP), (-0.009, TAIL_BASE)]
TAIL = {0: TAIL0, 1: [TAIL0[i] for i in (0, 1, 3, 4)], 2: [(0.0, TAIL_BASE), (0.024, TAIL_TIP), (-0.024, TAIL_TIP)]}
FOLD_K, FOLD_ROLL, FOLD_BACK = 0.25, -60.0, 0.015
PART = {"body": 0, "wing_top": 1, "wing_under": 2, "tail_top": 3, "tail_under": 4, "cap": 5}
EPS = 0.0012


def body_uv(f, arc):
    return (0.02 + (0.085 - f) * S, 0.02 + arc * S)


def cap_uv(p):
    return (0.86 + (p[0] + 0.01) * S, 0.05 + (p[2] + 0.004) * S)


def wing_uv(a, f, side):
    return (0.02 + (a - 0.016) * S, (0.665 if side > 0 else 0.335) + (f + 0.062) * S)


def tail_uv(x, f, side):
    return (0.56 + (x + 0.028) * S, 0.02 + (-0.044 - f) * S)


def wing_z(a):
    return HINGE_Z + max(a - HINGE_X, 0.0) * np.tan(DIHEDRAL)


def tail_z(f):
    return 0.007 + (f - TAIL_BASE) * 0.08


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
    fb.tail(b, TAIL[level], -0.105, tail_z, (PART["tail_top"], PART["tail_under"]), tail_uv, mo_tail, EPS)
    return b.finish(f"{PIECE}_lod{level}", mat)


C = {k: fa.hexc(v) for k, v in {
    "back": "#6c84a2", "crown": "#7590ae", "coverts": "#86a0bd", "flight": "#2d2e33", "edge": "#4e5258",
    "secondary": "#5f7590",
    "under": "#b7bbc1", "under_dark": "#6c6f75", "breast": "#b95d2e", "throat": "#c86f3c",
    "belly": "#e9e0c6", "tail": "#34373c", "beak": "#38353a", "eye": "#0c0c0e", "ring": "#c8c2b4"}.items()}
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


def paint(P, part, variant):
    x, f, z = P[:, 0], P[:, 1], P[:, 2]
    n = len(P)
    rgb = np.zeros((n, 3), np.float32)
    rough = np.full(n, 0.78, np.float32)
    height = np.zeros(n, np.float32)
    # Body.
    zc = np.interp(f, ST[:, 0], ST[:, 3])
    hh = np.maximum(np.interp(f, ST[:, 0], ST[:, 2]), 1e-4)
    v = np.clip((z - zc) / hh, -1.5, 1.5)
    blue = fa.mix(C["back"], C["crown"], fa.smoothstep(0.02, 0.06, f))
    warm = fa.mix(C["breast"], C["throat"], fa.smoothstep(0.03, 0.06, f))
    warm = fa.mix(C["belly"], warm, fa.smoothstep(-0.026, 0.0, f))
    # Blue reaches lower on the head (to the gape) than on the body (upper flank).
    edge = 0.05 - 0.35 * fa.smoothstep(0.030, 0.050, f)
    col = fa.mix(warm, blue, fa.smoothstep(edge - 0.12, edge + 0.08, v))
    col = fa.mix(col, C["belly"], fa.smoothstep(-0.03, -0.05, f) * fa.smoothstep(0.1, -0.3, v))
    beak = f > 0.0655
    col[beak] = fa.mix(C["beak"], C["beak"] * 1.35, fa.smoothstep(0.075, 0.068, f[beak]))
    ze = 0.0215
    d = np.hypot(f - 0.052, z - ze)
    side = np.abs(x) > 0.008
    eye = side & (d < 0.0047)
    for r, c in ((0.0047, "ring"), (0.0036, "eye")):
        col = fa.mix(col, C[c], fb.disc(d, r, 1.0 / (S * ATLAS)) * side)
    body = part == PART["body"]
    rgb[body] = col[body]
    height[body] = np.where(eye, 0.0006 * np.clip(1 - (d / 0.0047) ** 2, 0, 1), 0.0)[body]
    rough[body & beak] = 0.42
    rough[body & side & (d < 0.0036)] = 0.12
    # Wings: coverts forward and inboard, charcoal flight feathers with lighter edges and tips.
    a = np.abs(x)
    le, te = le_te(a)
    c = np.clip((f - te) / np.maximum(le - te, 1e-4), 0, 1)  # 0 trailing edge, 1 leading edge
    prim = a > 0.11
    spacing = np.where(prim, 0.013, 0.010)
    k, t = feathers(np.where(prim, a + (le - f) * 0.35, a), spacing)
    tip = fa.smoothstep(0.16, 0.0, c)  # trailing tips: the gaps widen into notches
    sep = np.clip(np.minimum(t, 1 - t) / (0.10 + 0.30 * tip), 0, 1)  # dark line between feathers
    flight = np.clip(fa.smoothstep(0.60, 0.48, c) + fa.smoothstep(0.115, 0.14, a), 0, 1)
    # Inner flight feathers (secondaries) stay slate; the outer hand (primaries) is charcoal (ref-1).
    dark = fa.mix(C["secondary"], C["flight"], fa.smoothstep(0.085, 0.12, a))
    fcol = dark * (0.62 + 0.38 * sep)[:, None]
    fcol = fa.mix(fcol, C["edge"] * 1.25, tip * sep * 0.55)
    ck, ct = feathers(f + a * 0.25, 0.007)
    cov = C["coverts"] * (0.93 + 0.09 * np.sin(np.pi * ct))[:, None]
    wtop = fa.mix(cov, fcol, flight)
    wtop = fa.mix(wtop, C["back"], fa.smoothstep(0.035, 0.018, a))
    wh = 0.00018 * sep * flight + 0.0001 * np.sin(np.pi * ct) * (1 - flight)
    wund = fa.mix(C["under"], C["under_dark"], flight * (0.7 + 0.3 * sep))
    wt, wu = part == PART["wing_top"], part == PART["wing_under"]
    rgb[wt], rgb[wu] = wtop[wt], wund[wu]
    height[wt], height[wu] = wh[wt], (0.00015 * sep * flight)[wu]
    rough[wt | wu] = 0.7
    # Tail: charcoal feathers fanned along f, blue-grey at the base, lighter tips.
    tk, tt = feathers(x + 0.03, 0.0075)
    tsep = np.clip(np.minimum(tt, 1 - tt) / 0.15, 0, 1)
    tcol = fa.mix(C["edge"], C["tail"], 0.5 + 0.5 * tsep)
    tcol = fa.mix(tcol, C["back"], fa.smoothstep(-0.062, -0.048, f))
    tcol = fa.mix(tcol, C["edge"] * 1.15, fa.smoothstep(-0.100, -0.110, f) * (1 - tsep) * 0.6)
    tp = (part == PART["tail_top"]) | (part == PART["tail_under"])
    rgb[tp] = tcol[tp]
    height[tp] = (0.00015 * tsep)[tp]
    rgb[part == PART["cap"]] = C["tail"]
    return {"rgb": np.clip(rgb, 0, 1), "rough": rough, "metal": np.zeros(n, np.float32), "height": height,
            "px_per_m": S * ATLAS}


def hooks(part):
    top = np.isin(part, [PART["body"], PART["wing_top"], PART["tail_top"]])
    return np.where(top, 0.2, 0.05).astype(np.float32), np.full(len(part), 0.3, np.float32)


mat = fa.setup(PIECE)
lods = [build(i, mat) for i in range(3)]
texel = fa.density(lods[0], ATLAS)
for o in lods[1:]:
    o.hide_render = True
fa.bake_ao = fb.bake_ao([PART["body"], PART["tail_top"], PART["tail_under"], PART["cap"]])
stats = fa.paint_maps(lods[0], ATLAS, paint, [(0, None)], out, PIECE, skip_bake, MASK_SIZE, hooks)
for o in lods[1:]:
    o.hide_render = False
EXTRAS = {
    "form": "bird", "frame": "runtime +z forward, +y up; pivot at the body centre on the shoulder hinge line",
    "realLengthM": 0.197, "realSpanM": 0.40, "pivotToFeetM": 0.026,
    "tc1": {"u": "wing weight: 0 body and tail, (|x| - hingeX) / (tipX - hingeX) on the wings, above 0 at the root",
            "v": "tail weight: 0 at the tail base (z = -0.046), 1 at the tail tip (z = -0.112)"},
    "hinge": {"x": HINGE_X, "y": HINGE_Z, "tipX": TIP_X, "tailBaseZ": TAIL_BASE, "tailTipZ": TAIL_TIP},
    "flap": "U > 0: rotate (|x| - hingeX, y - hingeY) about the hinge line by sign(x) * theta",
    "fold": {"k": FOLD_K, "rollDeg": FOLD_ROLL, "back": FOLD_BACK,
             "rule": "U > 0: scale (|x| - hingeX, y - hingeY) by k, then flap it by rollDeg (down), z -= back * U"},
    "placeholder": {"lengthM": 1.5125, "spanM": 2.875, "scaleToMatch": 7.2},
}
tris = fa.export_piece(PIECE, lods, out, __file__, EXTRAS, texel, ATLAS, MASK_SIZE, stats, skip_bake)
assert all(t <= c for t, c in zip(tris, TRI_CEILING)), (tris, TRI_CEILING)
