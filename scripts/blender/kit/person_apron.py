"""person_apron: a stocky shopkeeper, sleeves rolled, in a long canvas apron (PRD P6; the fifth figure of
assets-source/refs/townsfolk ref-1; docs/kit/town-contract.md "People"). Scripted route; parts in
_townsfolk_parts.py. Kind `prop`, one slot. The shirt is the upper garment, the trousers the lower; the
apron keeps its canvas colour."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _townsfolk as tf
import _townsfolk_parts as tp
from _townsfolk_parts import C, cloth, folds, gauss, ss

out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
tp.colours(skin="#efa67d", skin_red="#e0805f", skin_dark="#b87350", lip="#bd6a58", hair="#5e412c", hair_dark="#38251a", brow="#46301f",
           iris="#3d2a1e", apron="#b7a27e", apron_dark="#80694a", shoe="#38302c", shoe_dark="#1e1917", sole="#1a1614")
B = tp.Build("person_apron", out, height=1.735, hip=0.870, knee=0.475, ankle=0.085, shoulder=1.345, elbow=1.058, wrist=0.826,
             sx=1.10, st=1.18, kz=1.02, ka=1.17, hand=1.05, foot=1.03, foot_x=0.103, neck=1.14)
HEM, WAIST, Z = 0.342, 0.985, B.zb

# Head: broad and round, a short nose, thick brows, brown hair combed over from a side parting.
F = tp.face(**tp.mouth(w=0.0290, z=1.5570, smile=0.0068, up=0.85, low=1.0),
            face=((0, 0.039, 1.590), (0.0690, 0.0735, 0.090)), cheek=((0.0365, 0.0730, 1.5900), (0.0320, 0.0305, 0.0300)),
            jaw=((0.0480, 0.010, 1.556), (0.0150, 0.080, 1.5260), 0.0215, 0.0190), chin=((0, 0.0945, 1.5250), (0.0230, 0.0200, 0.0180)),
            bridge=((0, 0.1000, 1.641), (0, 0.1225, 1.5970), 0.0076, 0.0092), tip=((0, 0.1255, 1.5950), (0.0112, 0.0110, 0.0100)),
            ala=((0.0110, 0.1165, 1.5905), (0.0068, 0.0100, 0.0070)), nostril=((0.0060, 0.1220, 1.5815), (0.0034, 0.0050, 0.0032)),
            neck=((0, -0.020, 1.43), (0, -0.012, 1.56), 0.0640, 0.0590), lids=(0.0140, 0.0049, 0.0036))
SIDE = [(0.098, 1.80), (0.092, 1.712), (0.076, 1.702), (0.052, 1.690), (0.044, 1.655), (0.034, 1.630), (0.028, 1.612), (0.014, 1.612),
        (0.011, 1.640), (-0.018, 1.640), (-0.024, 1.606), (-0.044, 1.580), (-0.080, 1.564), (-0.18, 1.558), (-0.18, 1.80)]


def hair_sdf(P):
    d = tf.smin(tf.ellipsoid(P, (0, 0.002, 1.6620), (0.0850, 0.1140, 0.1010)), tf.ellipsoid(P, (-0.012, 0.046, 1.7200), (0.066, 0.060, 0.040)), 0.020)
    d = tf.smin(d, tf.ellipsoid(P, (0, -0.040, 1.606), (0.0690, 0.0660, 0.055)), 0.03)
    # The hairline climbs at the temples.
    return tf.smax(d, tf.sd_poly(P[:, 1] + 0.10 * np.maximum(np.abs(P[:, 0]) - 0.030, 0) * (P[:, 2] > 1.66), P[:, 2], SIDE), 0.005)


def parting(P):
    x, f, z = P.T
    return (-0.0045 * gauss(x - 0.034, 0, 0.0030) * ss(1.70, 1.72, z) * ss(-0.05, 0.0, f)
            + 0.0022 * np.sin((x * 0.8 + f * 0.55) * 170) * ss(1.690, 1.715, z))


B.head(F, [tp.hair_layer(hair_sdf, along=(0.55, -0.80, 0.18), wave=parting, depth=0.0030)], top0=(62, 50, 39), eye_z=1.5950, scale=(1.20, 1.10, 1.09), cols=[5.5, 11.5, 21, 31, 42, 57, 76, 97, 120, 145],
       paint=dict(iris=0.0063, brow=(0.0150, 0.0505, 1.6490, 0.0044, 0.0050), cheek=0.60, shade_top=0.10, stubble=0.22))
B.ears(dx=0.0035)

STR = [(0.076, 1.235), (0.080, Z(1.39)), (0.092, Z(1.47))]
BSTR = [(0.0, 1.235), (0.050, Z(1.40)), (0.095, Z(1.47))]
VEE = lambda z: 0.040 * ss(Z(1.375), Z(1.475), z)  # noqa: E731


def strap_sd(P):
    x, f, z = P.T
    X = np.abs(x)
    d = np.where(f > -0.02, tf.sd_line(X, z, STR), np.minimum(tf.sd_line(X, z, BSTR), tf.sd_line(X, z, [(0.0, 1.235), (0.13, WAIST)])))
    return 0.0125 - d


def shirt_relief(P, phi, t):
    x, f, z = P.T
    X, fr, pf = np.abs(x), ss(0.0, 0.03, f), np.abs(phi)
    d = 0.0030 * ss(-0.0015, 0.0015, strap_sd(P))
    d -= fr * 0.0050 * ss(0.0, 0.004, VEE(z) - X)
    d += fr * 0.0016 * tf.raised(X - 0.016, 0.0018) * (z < Z(1.40)) + tp.buttons(P, [(0.0, Z(1.352))], 0.0068, 0.0030)
    d += 0.0105 * folds(P, 0.050, 0.090, 201, 0.3) * gauss(z, 1.05, 0.09) * ss(0.7, 1.2, pf)
    d += (1 - fr) * 0.0110 * folds(P, 0.110, 0.060, 221) * gauss(z, 1.25, 0.10)
    band = np.abs(z - WAIST) - 0.0125
    return d + (1 - fr) * 0.0032 * tf.raised(band, 0.0015)


def shirt_paint(a, t, P, cav):
    x, f, z = P.T
    skin = np.where(f > 0, VEE(z) - np.abs(x), -1.0)
    ties = np.where(f < 0.05, 0.0125 - np.abs(z - WAIST), -1.0)
    r = tp.compose(P, cav, [(None, "upper", None), (skin, "skin", "skin_dark"), (np.maximum(strap_sd(P), ties), "apron", "apron_dark")])
    r.update(rough=0.80, snow=0.40 * ss(Z(1.42), Z(1.47), z), wet=0.35)
    return r


low = [(0.52, 0.2140, 0.166, 0.152, -0.008, 2.30, 1.165, 1.165, 1.165), (0.36, 0.2120, 0.172, 0.144, -0.006, 2.30, 1.045, 1.045, 1.045),
       (0.22, 0.2090, 0.166, 0.144, -0.006, 2.30, 0.945, 0.945, 0.945), (0.08, 0.2060, 0.150, 0.146, -0.006, 2.30, 0.870, 0.870, 0.870)]
CO = ([0, 24, 46, 58, 91, 124, 152, 180], [0, 30, 58, 91, 124, 180], [0, 58, 91, 124, 180])
torso = B.torso(low, shirt_relief, shirt_paint, t0=0.08, cols=CO,
                rows={0: [0.08, 0.22, 0.30, 0.42, 0.52, 0.635, 0.73, 0.822, 0.89, 0.95, 1], 1: [0.08, 0.30, 0.50, 0.635, 0.73, 0.822, 0.90, 1], 2: [0.08, 0.635, 0.822, 0.90, 1]})
B.lips.append(tf.Lip(torso, "t", 0.08, lambda P, N: -0.020 * N, 0.012, lods=(0, 1)))
B.collar("shirt", r=1.13, z=0.004, upper=True, long=1.05)
B.sleeves(short=1.062)
B.forearms(1.090)
B.hands()
B.trousers(wide=1.13, deep=1.22, waist=0.935, thigh=1.13, cuff=1.13)
B.shoes()

# Apron: a bib on the chest widening round the waist to a long skirt open behind.
AP = np.array([  # z, half width, front, centre f, half angle deg, wrap back
    (HEM, 0.2640, 0.205, -0.014, 122.0), (0.50, 0.2520, 0.194, -0.012, 120.0), (0.68, 0.2400, 0.186, -0.010, 117.0), (0.86, 0.2270, 0.180, -0.008, 112.0),
    (WAIST, 0.2205, 0.1810, -0.006, 100.0), (1.045, 0.2190, 0.1835, -0.006, 74.0), (1.13, 0.2190, 0.1770, -0.007, 42.0), (1.235, 0.2200, 0.1660, -0.009, 28.0)])


def apron_surf(a, t):
    """a in [-1, 1] across; t 0 the hem to 1 the top of the bib."""
    a, z = np.asarray(a, float), HEM + (1.235 - HEM) * np.asarray(t, float)
    v = tf.pchip(AP[:, 0], AP[:, 1:], z)
    phi = a * np.radians(v[:, 3])
    c, s = np.cos(phi), np.sin(phi)
    P = np.stack([v[:, 0] * tf.sexp(s, 2.3), v[:, 2] + np.where(c > 0, v[:, 1], v[:, 0] * 0.80) * tf.sexp(c, 2.3), z], 1)
    k = ss(0.90, 0.50, z)
    d = 0.0085 * k * np.sin(phi * 6.0 + 0.8 * np.sin(phi * 2.5 + 0.7)) + 0.0080 * folds(P, 0.14, 0.045, 231, 0.0) * k
    d += 0.0090 * folds(P, 0.030, 0.130, 241, 0.0) * gauss(z, WAIST + 0.005, 0.045)
    e = np.minimum(1 - np.abs(a), 1.0) * v[:, 0] * np.radians(v[:, 3])
    d -= 0.0014 * gauss(e, 0.011, 0.0016) + 0.0014 * gauss(z, HEM + 0.028, 0.0018) + 0.0014 * gauss(z, 1.235 - 0.022, 0.0018)
    return P + np.stack([s, c, 0 * s], 1) * d[:, None]


MO = tp.hem_motion(0.930, 0.650)


def apron_paint(a, t, P, cav):
    rgb = cloth(P, cav, 141, "apron", "apron_dark", 0.15)
    rgb = tf.fa.mix(rgb, C["apron_dark"], 0.30 * ss(0.62, 0.40, P[:, 2]) * (0.5 + tp.tone(P, 0.06, 151)))
    return {"rgb": rgb, "rough": 0.86, "snow": 0.10, "wet": 0.4}


AC = ([-1, -0.86, -0.68, -0.5, -0.33, -0.16, 0, 0.16, 0.33, 0.5, 0.68, 0.86, 1], [-1, -0.7, -0.4, 0, 0.4, 0.7, 1], [-1, -0.62, -0.25, 0.25, 0.62, 1])
AT = lambda *zs: [(z - HEM) / (1.235 - HEM) for z in zs]  # noqa: E731
apron = tf.Chart("apron", apron_surf, (-1, 1), (0, 1), {i: AC[i] for i in range(3)},
                 {0: AT(HEM, 0.45, 0.56, 0.68, 0.80, 0.91, WAIST, 1.045, 1.13, 1.235), 1: AT(HEM, 0.52, 0.74, WAIST, 1.09, 1.235), 2: AT(HEM, 0.56, 0.80, 1.00, 1.235)},
                 MO, apron_paint, weight=0.50, eps=(0.03, 0.012), facing=(0, 1, 0))
B.charts.append(apron)
B.inside(apron, {i: AC[i] for i in range(3)}, {0: AT(HEM, 0.62, 0.88), 1: AT(HEM, 0.62, 0.88), 2: AT(HEM, 0.88)})

if __name__ == "__main__":
    B.finish(__file__)
