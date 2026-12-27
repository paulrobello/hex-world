"""person_scarf: an older woman in a belted knee-length coat and a red headscarf (PRD P6; the second figure of
assets-source/refs/townsfolk ref-1; docs/kit/town-contract.md "People"). Scripted route; parts in
_townsfolk_parts.py. Kind `prop`, one slot. The coat is the upper garment; the scarf and the edge of the
skirt keep their own colours, so the lower colour shows nowhere."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _townsfolk as tf
import _townsfolk_parts as tp
from _townsfolk_parts import cloth, deg, folds, gauss, ss

out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
tp.colours(skin="#efad86", skin_red="#e07f66", skin_dark="#bf7c5a", lip="#b8453f", hair="#a9a49c", hair_dark="#716c67", brow="#7d736b",
           iris="#4a3a2c", scarf="#a5202a", scarf_dark="#5f1018", skirt="#8d8a7d", skirt_dark="#66645a", leg="#cf9070", shoe="#4b3a31",
           shoe_dark="#2a1f1a", sole="#241a15", blouse="#dccbb4", blouse_dark="#b3a28c")
B = tp.Build("person_scarf", out, height=1.677, hip=0.845, knee=0.460, ankle=0.080, shoulder=1.318, elbow=1.040, wrist=0.808,
             sx=0.86, st=0.93, kz=0.90, ka=0.90, hand=0.86, foot=0.88, foot_x=0.078, neck=0.93)
HEM, SKIRT_HEM, WAIST = 0.362, 0.328, 0.985

# Head: a round face, grey waves at the brow, the scarf over them and tied under the chin.
F = tp.face(tp.FEMALE, **tp.mouth(w=0.0275, z=1.5585, smile=0.0072, up=0.95, low=1.05),
            face=((0, 0.039, 1.592), (0.0660, 0.0715, 0.088)), cheek=((0.0345, 0.0725, 1.5950), (0.0305, 0.0295, 0.0285)),
            jaw=((0.0400, 0.010, 1.562), (0.0110, 0.080, 1.5290), 0.0180, 0.0165), lids=(0.0138, 0.0050, 0.0036))
OPEN = tp.mirror([(0, 1.7060), (0.030, 1.7030), (0.053, 1.6860), (0.0655, 1.6520), (0.0680, 1.6100), (0.0620, 1.5650), (0.0420, 1.5230), (0, 1.5080)])
LINE = [(0, 1.6930), (0.022, 1.6860), (0.044, 1.6700), (0.057, 1.6420), (0.075, 1.60), (0.075, 1.49), (-0.075, 1.49), (-0.075, 1.60),
        (-0.060, 1.6400), (-0.052, 1.6660), (-0.030, 1.6860), (-0.012, 1.6950)]


def hair_sdf(P):
    d = tf.smin(tf.ellipsoid(P, (0, 0.012, 1.664), (0.0800, 0.1070, 0.0800)), tf.ellipsoid(P, (0.022, 0.088, 1.6930), (0.040, 0.030, 0.020)), 0.012)
    return tf.smax(d, -tp.prism(P, LINE, 0.030), 0.004)


def scarf_sdf(P):
    d = tf.smin(tf.ellipsoid(P, (0, -0.010, 1.650), (0.0945, 0.1230, 0.1160)), tf.ellipsoid(P, (0, -0.006, 1.560), (0.0890, 0.0980, 0.0800)), 0.050)
    d = tf.smin(d, tf.ellipsoid(P, (0, 0.050, 1.500), (0.052, 0.046, 0.026)), 0.026)
    return tf.smax(d, -tp.prism(P, OPEN, 0.004, 0.010), 0.006)


def scarf_relief(P):
    x, f, z = P.T
    rim = np.abs(tf.sd_poly(x, z, OPEN))
    r = 0.0022 * gauss(rim, 0.004, 0.0035) * (f > 0.0) - 0.0012 * gauss(rim, 0.0115, 0.0018) * (f > 0.0)
    # Folds pulled from the crown and the nape to the knot.
    fan = np.arctan2(np.abs(x) + 0.004, z - 1.490)
    r += 0.0042 * (folds(np.stack([fan * 0.10, f * 0.35, z * 0.12], 1), 0.05, 0.020, 611)) * ss(1.70, 1.60, z)
    r += 0.0030 * folds(P, 0.070, 0.140, 621, 0.7) * ss(0.02, -0.03, f)
    return r


def scarf_paint(P, cav):
    return cloth(P, cav * 0.7, 63, "scarf", "scarf_dark", 0.13), 0.66


wave = lambda P: 0.0042 * np.sin(P[:, 0] * 150 + P[:, 2] * 95) * (P[:, 1] > 0.02)  # noqa: E731
layers = [tp.hair_layer(hair_sdf, along=(0.85, -0.10, -0.50), wave=wave, depth=0.0020), tp.Layer(scarf_sdf, scarf_relief, scarf_paint)]
B.head(F, layers, top0=(66, 56, 46, 37), eye_z=1.5360, scale=(1.15, 1.05, 1.04),
       paint=dict(iris=0.0063, age=0.55, brow=(0.0155, 0.0470, 1.6505, 0.0046, 0.0030), brow_k=0.70, cheek=0.62, shade_top=0.16, lash=0.75))

# Coat: lapels, a belt with a buckle, buttons, a full skirt.
Z = B.zb
LAP = [(x * 0.92, float(Z(z))) for x, z in [(0.012, 1.300), (0.092, 1.368), (0.108, 1.404), (0.080, 1.410), (0.088, 1.440), (0.074, 1.468), (0.02, 1.52), (0.0, 1.52)]]
VEE = lambda z: 0.056 * ss(Z(1.352), Z(1.475), z)  # noqa: E731
BTN = [(0.010, 1.120), (0.010, 0.885), (0.010, 0.760)]


def coat_relief(P, phi, t):
    x, f, z = P.T
    X, fr, pf = np.abs(x), ss(0.0, 0.03, f), np.abs(phi)
    d = fr * 0.0060 * tf.raised(tf.sd_poly(X, z, LAP), 0.0028) + (1 - fr) * 0.0050 * ss(0.874, 0.884, t)
    d -= fr * 0.0060 * ss(0.0, 0.004, VEE(z) - X)
    # The front edge laps left over right.
    d += fr * 0.0022 * ss(-0.020, -0.0225, -x) * 0 + fr * 0.0020 * ss(-0.0205, -0.0185, x) * (z < Z(1.33)) * ss(0.12, 0.05, X)
    d += 0.010 * gauss(np.hypot((X - 0.062) / 0.066, (z - 1.200) / 0.085), 0, 1.0) * (f > 0)
    d += tp.buttons(P, BTN, 0.0125, 0.0055)
    belt = np.abs(z - WAIST) - 0.0215
    d += 0.0058 * tf.raised(belt, 0.0022) - 0.0010 * gauss(np.abs(z - WAIST), 0.0165, 0.0012)
    bk = np.maximum(np.abs(x) - 0.024, np.abs(z - WAIST) - 0.027)
    d += fr * (0.0042 * tf.raised(bk, 0.0018) - 0.0040 * tf.raised(bk + 0.0075, 0.0016))
    # Cloth drawn in by the belt, falling in soft flutes that deepen to the hem.
    d += 0.0080 * folds(P, 0.075, 0.030, 201, 0.1) * gauss(z, WAIST + 0.055, 0.050) * (z > WAIST)
    lo = ss(WAIST - 0.02, 0.70, z)
    d += (0.0050 + 0.0080 * ss(0.75, HEM, z)) * lo * np.sin(phi * 9.0 + 0.6 * np.sin(phi * 3 + 1.0)) * ss(0.10, 0.40, pf)
    d += 0.0060 * folds(P, 0.110, 0.050, 211, 0.1) * lo
    d -= 0.0014 * gauss(z, HEM + 0.032, 0.0018) + 0.0030 * ss(HEM + 0.010, HEM, z)
    # Slanted pocket welts.
    for s in (1, -1):
        d += 0.0036 * tf.raised(np.abs(tf.sd_line(s * x, z, [(0.118, 0.895), (0.142, 0.775)]) - 0.0) - 0.0065, 0.002) * (f > 0)
    d -= (1 - fr) * 0.0014 * gauss(x, 0, 0.0018)
    d += (1 - fr) * 0.0090 * folds(P, 0.110, 0.060, 221) * gauss(z, 1.23, 0.08)
    return d


def coat_paint(a, t, P, cav):
    x, f, z = P.T
    vee = np.where(f > 0, VEE(z) - np.abs(x), -1.0)
    r = tp.compose(P, cav, [(None, "upper", None), (vee, "blouse", "blouse_dark")])
    r.update(rough=0.76, snow=0.40 * ss(Z(1.42), Z(1.47), z), wet=0.35)
    r["rgb"] = (r["rgb"] * (1 - 0.10 * gauss(np.abs(z - WAIST), 0.023, 0.003))[:, None]).astype(np.float32)
    return r


low = [(0.52, 0.1560, 0.128, 0.122, -0.008, 2.25, 1.170, 1.170, 1.170), (0.36, 0.1480, 0.112, 0.109, -0.004, 2.20, 1.055, 1.055, 1.055),
       (0.24, 0.1440, 0.108, 0.106, -0.004, 2.20, 0.985, 0.985, 0.985), (0.10, 0.1640, 0.118, 0.126, -0.006, 2.20, 0.900, 0.900, 0.900),
       (-0.10, 0.1860, 0.132, 0.150, -0.008, 2.15, 0.780, 0.780, 0.780), (-0.45, 0.2130, 0.156, 0.186, -0.012, 2.10, 0.580, 0.580, 0.580),
       (-0.80, 0.2380, 0.176, 0.216, -0.016, 2.05, HEM, HEM, HEM)]
MO = tp.hem_motion(0.930, 0.620)
coat = B.torso(low, coat_relief, coat_paint, t0=-0.80, motion=MO, weight=0.54,
               cols=([0, 18, 36, 58, 80, 102, 124, 152, 180], [0, 30, 58, 91, 124, 180], [26, 62, 91, 124, 180]),
               rows={0: [-0.80, -0.62, -0.45, -0.25, -0.06, 0.10, 0.195, 0.24, 0.285, 0.42, 0.52, 0.635, 0.73, 0.822, 0.89, 0.95, 1],
                     1: [-0.80, -0.45, -0.06, 0.15, 0.24, 0.42, 0.635, 0.73, 0.822, 0.90, 1], 2: [-0.80, -0.10, 0.24, 0.635, 0.822, 0.90, 1]})
cols = {0: [deg(x) for x in tp.sym([0, 18, 36, 58, 80, 102, 124, 152, 180])], 1: [deg(x) for x in tp.sym([0, 30, 58, 91, 124, 180])], 2: [deg(x) for x in tp.sym([26, 62, 124, 180])]}
B.inside(coat, cols, {0: [-0.80, -0.45], 1: [-0.80, -0.45], 2: [-0.80, -0.45]})


# The skirt's edge under the coat.
def skirt_surf(a, t):
    z = SKIRT_HEM + (0.46 - SKIRT_HEM) * np.asarray(t, float)
    w, fr, bk = (np.interp(z, [SKIRT_HEM, 0.46], v) for v in ((0.226, 0.214), (0.164, 0.152), (0.203, 0.190)))
    s, c = np.sin(a), np.cos(a)
    k = 1 + 0.020 * np.sin(a * 9.0 + 0.6 * np.sin(a * 3 + 1.0))
    return np.stack([w * s * k, -0.016 + np.where(c > 0, fr, bk) * c * k, z], 1)


sk = tf.Chart("skirt", skirt_surf, (-np.pi, np.pi), (0, 1), {k: cols[k] for k in (0, 1)},
              {0: [0, 1], 1: [0, 1]}, MO, lambda a, t, P, cav: {"rgb": cloth(P, cav, 131, "skirt", "skirt_dark", 0.10), "rough": 0.8, "snow": 0.0, "wet": 0.35},
              weight=0.30, eps=(deg(4), 0.05))
B.charts.append(sk)

# Scarf ends: a knot under the chin and two tails.
_g = np.linspace(0.40, 1.0, 200)
_q = B.torso_surf(np.full(200, deg(14)), _g)
CHEST = lambda z: np.interp(z, _q[:, 2], _q[:, 1])  # noqa: E731
KN = np.array([0.0, 0.090, 1.372])


def tail_surf(a, t):
    t = np.asarray(t, float)
    k = np.clip(t, 0, 1)
    c = np.stack([0.006 + 0.050 * k ** 0.9, CHEST(KN[2] - 0.098 * k) * k ** 0.5 + (KN[1] - 0.004) * (1 - k ** 0.5) + 0.003, KN[2] - 0.002 - 0.098 * k], 1)
    w = np.interp(t, [0, 0.12, 0.55, 0.88, 1.0], [0.009, 0.014, 0.027, 0.018, 0.0])
    th = np.interp(t, [0, 0.12, 0.6, 1.0], [0.008, 0.008, 0.006, 0.0])
    u = np.array([0.88, 0.05, 0.46])
    P = c + np.cos(a)[:, None] * w[:, None] * u + np.sin(a)[:, None] * th[:, None] * np.array([0.05, 1.0, 0.0])
    P[:, 1] += 0.0035 * np.sin(np.cos(a) * 4.5 + 1.0) * ss(0.05, 0.3, t) * (np.sin(a) > 0)
    return P


def scarf_cloth(a, t, P, cav):
    return {"rgb": cloth(P, cav, 63, "scarf", "scarf_dark", 0.13), "rough": 0.66, "snow": 0.1, "wet": 0.35}


B.charts.append(tf.Chart("tail", tail_surf, (0, tf.TAU), (0, 1), {0: tf.ring_cols(6), 1: tf.ring_cols(4), 2: tf.ring_cols(3)},
                         {0: [0, 0.12, 0.55, 0.88, 1], 1: [0, 0.5, 1], 2: [0, 0.55, 1]}, tf.const_motion(tf.BODY, 0), scarf_cloth, weight=0.62, mirror=True, eps=(0.3, 0.04)))


def knot_surf(a, t):
    el = np.pi * (np.asarray(t, float) - 0.5)
    r = 1 + 0.10 * np.sin(a * 3 + 0.5)
    return KN + np.stack([0.0215 * np.sin(a) * np.cos(el) * r, 0.0155 * np.cos(a) * np.cos(el), 0.0165 * np.sin(el)], 1)


B.charts.append(tf.Chart("knot", knot_surf, (0, tf.TAU), (0, 1), {0: tf.ring_cols(7), 1: tf.ring_cols(5), 2: tf.ring_cols(3)}, {0: [0, 0.25, 0.5, 0.75, 1], 1: [0, 0.5, 1], 2: [0, 0.5, 1]},
                         tf.const_motion(tf.BODY, 0), scarf_cloth, weight=0.62, eps=(0.3, 0.06)))

B.sleeves()
B.hands()
B.low_legs([(0.62, 0.0, 0.050, 0.055), (0.46, 0.002, 0.0460, 0.0500), (0.36, -0.010, 0.0480, 0.0520), (0.30, -0.012, 0.0480, 0.0530),
            (0.20, -0.012, 0.0380, 0.0420), (0.12, -0.012, 0.0290, 0.0330), (0.080, -0.008, 0.0290, 0.0370), (0.046, 0.002, 0.0330, 0.0560)], top=0.560)
B.shoes(pump=True)

if __name__ == "__main__":
    B.finish(__file__)
