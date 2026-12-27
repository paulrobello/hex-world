"""person_cardigan: a young woman in a cardigan over a white blouse and a calf-length skirt (PRD P6; the
fourth figure of assets-source/refs/townsfolk ref-1; docs/kit/town-contract.md "People"). Scripted route;
parts in _townsfolk_parts.py. Kind `prop`, one slot. The cardigan is the upper garment, the skirt the lower."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _townsfolk as tf
import _townsfolk_parts as tp
from _townsfolk_parts import cloth, deg, folds, gauss, ss

out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
tp.colours(skin="#f3b08a", skin_red="#ea8a6c", skin_dark="#c5805c", lip="#bb4640", hair="#7a5234", hair_dark="#4a2f1f", hair_light="#9b6d47",
           brow="#5a3c29", iris="#3f2a1c", blouse="#efece4", blouse_dark="#c3bfb3", shirt="#efece4", leg="#dc9a78", shoe="#6a3a2a", shoe_dark="#3d2018", sole="#2e1a14")
B = tp.Build("person_cardigan", out, height=1.612, hip=0.830, knee=0.452, ankle=0.079, shoulder=1.262, elbow=1.000, wrist=0.790,
             sx=0.765, st=0.84, kz=0.84, ka=0.80, hand=0.82, foot=0.84, foot_x=0.074, neck=0.86)
HEM, WAIST, CARD, Z = 0.318, 0.965, 0.800, B.zb

# Head: an oval young face, brown hair parted on her right and falling in waves to the shoulders.
F = tp.face(tp.FEMALE, **tp.mouth(w=0.0265, z=1.5590, smile=0.0066, up=1.05, low=1.15), lids=(0.0150, 0.0064, 0.0042))
OPEN = [(-0.020, 1.7060), (-0.040, 1.6950), (-0.0560, 1.6700), (-0.0670, 1.6300), (-0.0670, 1.5800), (-0.0590, 1.5300), (-0.0560, 1.40),
        (0.0560, 1.40), (0.0590, 1.5300), (0.0670, 1.5800), (0.0670, 1.6250), (0.0590, 1.6560), (0.0420, 1.6800), (0.012, 1.6990)]


def hair_sdf(P):
    Q = np.stack([np.abs(P[:, 0]), P[:, 1], P[:, 2]], 1)
    d = tf.ellipsoid(P, (0, -0.004, 1.6660), (0.0960, 0.1190, 0.0990))
    d = tf.smin(d, tf.ellipsoid(P, (0.022, 0.066, 1.7080), (0.058, 0.044, 0.030)), 0.022)
    d = tf.smin(d, tf.cone(Q, (0.072, 0.006, 1.620), (0.083, 0.004, 1.520), 0.034, 0.037), 0.030)
    d = tf.smin(d, tf.ellipsoid(P, (0, -0.058, 1.565), (0.098, 0.062, 0.088)), 0.030)
    return tf.smax(d, -tp.prism(P, OPEN, 0.020, 0.010), 0.006)


def wave(P):
    x, f, z = P.T
    return (0.0036 * np.sin(z * 118 + np.abs(x) * 30 + f * 16) * ss(1.655, 1.61, z)
            + 0.0026 * np.sin(np.hypot(x + 0.022, (z - 1.72) * 1.2) * 190) * ss(1.655, 1.69, z) * ss(0.0, 0.04, f)
            - 0.0040 * gauss(x + 0.022, 0, 0.0030) * ss(1.70, 1.715, z) * ss(-0.03, 0.02, f))


B.head(F, [tp.hair_layer(hair_sdf, along=("fall", -0.022, 0.0), wave=wave, depth=0.0026, light="hair_light")], web=0.012, top0=(66, 56, 46, 37), eye_z=1.4790, scale=(1.03, 1.00, 1.00),
       paint=dict(brow=(0.0150, 0.0475, 1.6510, 0.0056, 0.0031), brow_k=0.85, cheek=0.62, iris=0.0066, shade_top=0.10, lash=1.0))

# Cardigan, open over the blouse; the blouse and the top of the skirt are painted in its opening.
OP = lambda z: np.interp(z, [CARD, 0.90, WAIST, 1.10, Z(1.40), Z(1.475)], [0.036, 0.043, 0.047, 0.050, 0.056, 0.066])  # noqa: E731
BL = [(0.0, z) for z in (1.215, 1.150, 1.085, 1.020)]
CB = [(0.0, z) for z in (1.18, 1.105, 1.03, 0.955, 0.880, 0.825)]
SHOW = [(-0.034, Z(1.47)), (0.0, Z(1.385)), (0.034, Z(1.47)), (0.034, 1.60), (-0.034, 1.60)]


def torso_relief(P, phi, t):
    x, f, z = P.T
    X, fr, pf = np.abs(x), ss(0.0, 0.03, f), np.abs(phi)
    e = X - OP(z)
    d = -fr * 0.0062 * ss(0.0025, -0.0015, e) + fr * 0.0016 * gauss(e, 0.0165, 0.0016) * -1
    d += 0.0120 * gauss(np.hypot((X - 0.058) / 0.056, (z - 1.155) / 0.070), 0, 1.0) * (f > 0)
    d += tp.buttons(P, BL, 0.0066, 0.0030) * (z > WAIST)
    d += tp.buttons(P - np.stack([OP(z) + 0.0085, 0 * x, 0 * x], 1), CB, 0.0080, 0.0040)
    d += fr * 0.0014 * tf.raised(X - 0.0135, 0.0018) * (z > WAIST) * (z < Z(1.385))
    rib = ss(CARD + 0.045, CARD + 0.042, z)
    d += rib * (0.0010 * np.sin(phi * 95) - 0.0022) - 0.0016 * gauss(z, CARD + 0.0445, 0.0014)
    d += 0.0080 * folds(P, 0.050, 0.070, 201, 0.25) * gauss(z, 0.925, 0.075) * ss(0.45, 0.9, pf)
    d += 0.0050 * folds(P, 0.060, 0.022, 211, 0.1) * (e < 0) * gauss(z, 1.03, 0.07) * fr
    d += (1 - fr) * 0.0070 * folds(P, 0.100, 0.060, 221) * gauss(z, 1.17, 0.09)
    return d


def torso_paint(a, t, P, cav):
    x, f, z = P.T
    X = np.abs(x)
    op = np.where(f > 0, OP(z) - X, -1.0)
    skirt = np.minimum(op, WAIST - z)
    skin = np.minimum(op, -tf.sd_poly(X, z, SHOW))
    r = tp.compose(P, cav, [(None, "upper", None), (op, "blouse", "blouse_dark"), (skirt, "lower", None), (skin, "skin", "skin_dark")])
    r.update(rough=0.82, snow=0.35 * ss(Z(1.42), Z(1.47), z), wet=0.35, ao=1 - 0.22 * (op > 0) * ss(0.012, 0.0, op))
    return r


low = [(0.52, 0.1340, 0.118, 0.108, -0.008, 2.20, 1.130, 1.130, 1.130), (0.36, 0.1250, 0.100, 0.096, -0.003, 2.20, 1.015, 1.015, 1.015),
       (0.26, 0.1290, 0.099, 0.095, -0.003, 2.20, 0.950, 0.950, 0.950), (0.12, 0.1500, 0.108, 0.114, -0.004, 2.20, 0.870, 0.870, 0.870),
       (0.00, 0.1650, 0.117, 0.131, -0.006, 2.20, CARD, CARD, CARD)]
MO = tp.hem_motion(0.905, 0.590)
CO = ([0, 20, 38, 58, 91, 124, 152, 180], [0, 30, 58, 91, 124, 180], [0, 58, 91, 124, 180])
torso = B.torso(low, torso_relief, torso_paint, motion=MO, cols=CO,
                rows={0: [0, 0.12, 0.26, 0.36, 0.45, 0.54, 0.635, 0.73, 0.822, 0.89, 0.95, 1], 1: [0, 0.14, 0.34, 0.50, 0.635, 0.73, 0.822, 0.90, 1],
                      2: [0, 0.30, 0.635, 0.822, 0.90, 1]})
B.lips.append(tf.Lip(torso, "t", 0.0, lambda P, N: -0.016 * N, 0.012, lods=(0, 1)))

SK = np.array([  # z, half width, front, back, centre f
    (HEM, 0.2180, 0.170, 0.204, -0.016), (0.50, 0.1980, 0.152, 0.176, -0.012), (0.66, 0.1770, 0.132, 0.150, -0.009), (0.80, 0.1540, 0.108, 0.122, -0.006),
    (0.90, 0.1260, 0.088, 0.094, -0.004)])


def skirt_surf(a, t):
    a = np.asarray(a, float)
    z = HEM + (0.90 - HEM) * np.asarray(t, float)
    v = tf.pchip(SK[:, 0], SK[:, 1:], z)
    c, s = np.cos(a), np.sin(a)
    P = np.stack([v[:, 0] * tf.sexp(s, 2.1), v[:, 3] + np.where(c > 0, v[:, 1], v[:, 2]) * tf.sexp(c, 2.1), z], 1)
    k = ss(0.86, 0.45, z)
    d = (0.0030 + 0.0100 * k) * k * np.sin(a * 10.0 + 0.7 * np.sin(a * 3 + 0.4)) + 0.0060 * folds(P, 0.13, 0.035, 231, 0.0) * k
    d -= 0.0014 * gauss(z, HEM + 0.030, 0.0017) + 0.0028 * ss(HEM + 0.010, HEM, z)
    return P + np.stack([s, c, 0 * s], 1) * d[:, None]


def skirt_paint(a, t, P, cav):
    return {"rgb": cloth(P, cav, 101), "lower": 1.0, "rough": 0.80, "snow": 0.05, "wet": 0.4, "ao": 1 - 0.35 * ss(CARD - 0.03, CARD + 0.02, P[:, 2])}


SC = ([0, 18, 36, 54, 73, 93, 115, 136, 158, 180], [0, 30, 60, 91, 122, 152, 180], [0, 45, 91, 135, 180])
skirt = tf.Chart("skirt", skirt_surf, (-np.pi, np.pi), (0, 1), {i: [deg(x) for x in tp.sym(SC[i])] for i in range(3)},
                 {0: [0, 0.18, 0.38, 0.58, 0.78, 1], 1: [0, 0.38, 0.70, 0.86], 2: [0, 0.55, 0.85]}, MO, skirt_paint, weight=0.46, eps=(deg(4), 0.012))
B.charts.append(skirt)
B.inside(skirt, {i: [deg(x) for x in tp.sym(SC[i])] for i in range(3)}, {0: [0, 0.38], 1: [0, 0.38], 2: [0, 0.55]})
B.collar("blouse", r=1.0, z=0.002, long=0.95, dark="blouse_dark")
B.sleeves()
B.hands()
B.low_legs([(0.62, 0.0, 0.050, 0.055), (0.452, 0.002, 0.0430, 0.0470), (0.36, -0.010, 0.0430, 0.0480), (0.29, -0.012, 0.0430, 0.0480),
            (0.20, -0.012, 0.0340, 0.0380), (0.12, -0.012, 0.0265, 0.0310), (0.079, -0.008, 0.0270, 0.0350), (0.044, 0.002, 0.0310, 0.0530)], top=0.550)
B.shoes(pump=True)

if __name__ == "__main__":
    B.finish(__file__)
