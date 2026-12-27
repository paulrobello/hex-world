"""person_overcoat: an older man in a long overcoat and a trilby (PRD P6; the third figure of
assets-source/refs/townsfolk ref-1; docs/kit/town-contract.md "People"). Scripted route; parts in
_townsfolk_parts.py. Kind `prop`, one slot. The coat is the upper garment, the trousers the lower."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _townsfolk as tf
import _townsfolk_parts as tp
from _townsfolk_parts import cloth, deg, folds, gauss, ss

out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
tp.colours(skin="#eaa580", skin_red="#dd7d62", skin_dark="#b06f50", lip="#b4685a", hair="#c9c6c0", hair_dark="#8a8782", brow="#8d8780",
           iris="#43362b", hat="#4b4d52", hat_dark="#2b2c30", band="#26272b", tie="#5b2a28", tie_dark="#361615", shirt="#e4e0d5",
           shoe="#2c2826", shoe_dark="#171413", sole="#151211", leg="#cf9070")
B = tp.Build("person_overcoat", out, height=1.763, hip=0.875, knee=0.478, ankle=0.085, shoulder=1.355, elbow=1.070, wrist=0.828,
             sx=1.0, st=1.02, kz=1.0, ka=1.04, hand=1.0, foot=1.0, foot_x=0.092, neck=1.02)
HEM, Z = 0.330, B.zb

# Head: lean cheeks, a long nose, heavy brows, grey hair under the hat.
F = tp.face(**tp.mouth(w=0.0290, z=1.5555, smile=0.0066, up=0.70, low=0.85),
            face=((0, 0.039, 1.592), (0.0640, 0.0720, 0.092)), cheek=((0.0350, 0.0730, 1.6020), (0.0275, 0.0285, 0.0230)),
            jaw=((0.0430, 0.010, 1.558), (0.0140, 0.081, 1.5260), 0.0190, 0.0170), chin=((0, 0.0970, 1.5240), (0.0200, 0.0190, 0.0165)),
            bridge=((0, 0.1010, 1.641), (0, 0.1285, 1.5940), 0.0072, 0.0092), tip=((0, 0.1310, 1.5905), (0.0104, 0.0115, 0.0115)),
            ala=((0.0106, 0.1200, 1.5870), (0.0068, 0.0105, 0.0076)), nostril=((0.0060, 0.1265, 1.5775), (0.0034, 0.0052, 0.0034)),
            socket=((0.0335, 0.1190, 1.6325), (0.0185, 0.0180, 0.0120)), lids=(0.0138, 0.0044, 0.0034),
            neck=((0, -0.020, 1.43), (0, -0.010, 1.56), 0.0560, 0.0490))
SIDE = [(0.052, 1.76), (0.052, 1.660), (0.040, 1.634), (0.030, 1.612), (0.016, 1.612), (0.012, 1.640), (-0.018, 1.640), (-0.024, 1.610),
        (-0.044, 1.580), (-0.080, 1.560), (-0.18, 1.555), (-0.18, 1.76)]


def hair_sdf(P):
    shell = tf.smin(tf.ellipsoid(P, (0, 0.002, 1.656), (0.0830, 0.1130, 0.092)), tf.ellipsoid(P, (0, -0.040, 1.606), (0.0690, 0.0660, 0.062)), 0.03)
    return tf.smax(shell, tf.sd_poly(P[:, 1], P[:, 2], SIDE), 0.004)


B.head(F, [tp.hair_layer(hair_sdf, depth=0.0030)], eye_z=1.5640, scale=(1.13, 1.06, 1.05), el_top=48,
       paint=dict(iris=0.0063, age=1.0, brow=(0.0150, 0.0500, 1.6480, 0.0036, 0.0050), brow_k=0.80, cheek=0.55, lash=0.70))
B.ears(dx=0.001)

# Trilby: rings of (reach at the side, front reach, back reach, height, front dip); the crown is pinched.
HT = np.array([  # t, x, front, back, z
    (0.00, 0.0880, 0.1180, 0.1150, 1.6330), (0.10, 0.1300, 0.1650, 0.1560, 1.6330), (0.20, 0.1580, 0.1950, 0.1840, 1.6400),
    (0.225, 0.1590, 0.1960, 0.1850, 1.6440), (0.25, 0.1560, 0.1930, 0.1820, 1.6460), (0.36, 0.1220, 0.1560, 0.1470, 1.6400),
    (0.45, 0.0985, 0.1290, 0.1250, 1.6430), (0.47, 0.0965, 0.1265, 0.1230, 1.6480), (0.58, 0.0950, 0.1235, 0.1210, 1.6760),
    (0.80, 0.0880, 0.1090, 0.1130, 1.7360), (0.89, 0.0760, 0.0930, 0.1000, 1.7570), (0.95, 0.0480, 0.0600, 0.0660, 1.7620), (1.00, 0.0, 0.0, 0.0, 1.7560)])
HT[:, 4] = 1.6060 + (HT[:, 4] - 1.6330) * 1.208
HC = 0.008


def hat_surf(a, t):
    a, t = np.asarray(a, float), np.asarray(t, float)
    v = tf.pchip(HT[:, 0], HT[:, 1:], t)
    c, s = np.cos(a), np.sin(a)
    e = 2.15
    lo = np.where(c > 0, v[:, 1], v[:, 2])
    r = ((np.abs(s) / np.maximum(v[:, 0], 1e-6)) ** e + (np.abs(c) / np.maximum(lo, 1e-6)) ** e) ** (-1 / e)
    r = np.where(t >= 1 - 1e-9, 0.0, r)
    x, f, z = r * s, HC + r * c, v[:, 3].copy()
    brim = ss(0.46, 0.22, t) * ss(0.0, 0.10, t)
    # The brim turns down in front and up at the back and sides; the crown has a centre dent and two pinches.
    z += brim * (-0.0090 * np.maximum(c, 0) ** 2 + 0.0150 * np.maximum(-c, 0) ** 2 + 0.0130 * s * s)
    top = ss(0.72, 0.90, t)
    z -= top * 0.0200 * gauss(x, 0, 0.022) * ss(-0.10, 0.0, f) + ss(0.80, 0.95, t) * 0.004 * ss(0.0, -0.08, f)
    pin = gauss(f, 0.070, 0.030) * gauss(t, 0.80, 0.10)
    x = x * (1 - 0.16 * pin)
    bandz = ss(0.462, 0.472, t) * ss(0.605, 0.595, t)
    k = 1 + 0.018 * bandz
    return np.stack([x * k, HC + (f - HC) * k, z], 1)


def hat_paint(a, t, P, cav):
    rgb = cloth(P, cav * 0.6, 61, "hat", "hat_dark", 0.12)
    rgb = tf.fa.mix(rgb, cloth(P, cav * 0.5, 62, "band", "band", 0.08), ss(0.462, 0.470, t) * ss(0.605, 0.597, t))
    return {"rgb": rgb, "rough": 0.82, "snow": 0.55 * ss(0.22, 0.30, t), "wet": 0.35, "ao": 1 - 0.35 * ss(0.12, 0.0, t) - 0.20 * gauss(t, 0.455, 0.03)}


B.charts.append(tf.Chart("hat", hat_surf, (-np.pi, np.pi), (0, 1),
                         {0: [deg(x) for x in tp.sym([0, 14, 28, 42, 57, 73, 90, 108, 126, 144, 162, 180])], 1: [deg(x) for x in tp.sym([0, 30, 62, 100, 140, 180])],
                          2: [deg(x) for x in tp.sym([0, 50, 100, 145, 180])]},
                         {0: [0, 0.21, 0.24, 0.36, 0.46, 0.60, 0.80, 0.89, 0.95, 1], 1: [0, 0.22, 0.46, 0.80, 0.90, 1], 2: [0.05, 0.22, 0.46, 0.85, 1]},
                         tf.const_motion(tf.HEAD), hat_paint, weight=0.66, group="head", eps=(deg(4), 0.012)))

# Overcoat: long lapels, a fly front with three buttons, a vent.
LAP = [(x, float(Z(z))) for x, z in [(0.006, 1.160), (0.110, 1.318), (0.132, 1.366), (0.098, 1.374), (0.108, 1.412), (0.090, 1.452), (0.02, 1.52), (0.0, 1.52)]]
VEE = lambda z: 0.066 * ss(Z(1.245), Z(1.475), z) ** 0.85  # noqa: E731
TIE = [(-0.05, Z(1.500)), (0.0170, Z(1.468)), (0.0110, Z(1.428)), (0.0225, Z(1.33)), (0.0, Z(1.25)), (-0.05, Z(1.25))]
BTN = [(0.004, 1.085), (0.004, 0.925), (0.004, 0.765)]


def coat_relief(P, phi, t):
    x, f, z = P.T
    X, fr, pf = np.abs(x), ss(0.0, 0.03, f), np.abs(phi)
    d = fr * 0.0066 * tf.raised(tf.sd_poly(X, z, LAP), 0.0028) + (1 - fr) * 0.0060 * ss(0.874, 0.884, t)
    d -= fr * 0.0032 * gauss(tf.sd_line(X, z, [(0.100, Z(1.374)), (0.060, Z(1.400))]), 0, 0.0022)
    d -= fr * 0.0075 * ss(0.0, 0.004, VEE(z) - X)
    d += fr * 0.0060 * ss(0.0015, -0.0040, tf.sd_poly(X, z, TIE)) * (X < VEE(z))
    d += fr * 0.0024 * ss(-0.0330, -0.0310, x) * (z < Z(1.16)) * ss(0.12, 0.05, X)
    d += tp.buttons(P, BTN, 0.0125, 0.0055)
    lo = ss(1.00, 0.70, z)
    d += 0.0070 * lo * np.sin(phi * 7.0 + 0.8 * np.sin(phi * 2 + 1.0)) * ss(0.12, 0.45, pf)
    d += 0.0110 * folds(P, 0.055, 0.110, 201, 0.25) * gauss(z, 1.03, 0.11) * ss(0.35, 0.9, pf)
    d += 0.0065 * folds(P, 0.120, 0.055, 211, 0.4) * ss(1.02, 0.85, z)
    for s in (1, -1):
        d += 0.0044 * tf.raised(tf.sd_line(s * x, z, [(0.138, 0.925), (0.166, 0.790)]) - 0.0105, 0.0022) * (f > 0)
    d -= (1 - fr) * 0.0018 * gauss(x, 0, 0.0020)
    d -= 0.0012 * gauss(np.degrees(pf), 128, 0.9) * (z < Z(1.27))
    d += (1 - fr) * 0.0100 * folds(P, 0.110, 0.060, 221) * gauss(z, 1.26, 0.10)
    d -= 0.0014 * gauss(z, HEM + 0.036, 0.0018) + 0.0030 * ss(HEM + 0.010, HEM, z)
    return d


def coat_paint(a, t, P, cav):
    x, f, z = P.T
    X = np.abs(x)
    vee = np.where(f > 0, VEE(z) - X, -1.0)
    tie = np.minimum(-tf.sd_poly(X, z, TIE), vee)
    r = tp.compose(P, cav, [(None, "upper", None), (vee, "shirt", "shirt_dark"), (tie, "tie", "tie_dark")])
    r.update(rough=0.80, snow=0.45 * ss(Z(1.41), Z(1.47), z), wet=0.35)
    return r


low = [(0.52, 0.1880, 0.140, 0.136, -0.008, 2.30, 1.170, 1.170, 1.170), (0.34, 0.1920, 0.146, 0.136, -0.004, 2.30, 1.030, 1.030, 1.030),
       (0.18, 0.2010, 0.148, 0.140, -0.004, 2.30, 0.900, 0.900, 0.900), (-0.05, 0.2160, 0.154, 0.162, -0.006, 2.25, 0.740, 0.740, 0.740),
       (-0.40, 0.2360, 0.170, 0.196, -0.012, 2.20, 0.540, 0.540, 0.540), (-0.75, 0.2560, 0.186, 0.232, -0.018, 2.15, HEM, HEM, HEM)]
MO = tp.hem_motion(0.960, 0.640)
CO = ([0, 18, 36, 58, 80, 102, 124, 152, 180], [0, 30, 58, 91, 124, 180], [26, 60, 91, 124, 180])
coat = B.torso(low, coat_relief, coat_paint, t0=-0.75, motion=MO, weight=0.54, cols=CO,
               rows={0: [-0.75, -0.575, -0.40, -0.22, -0.05, 0.10, 0.22, 0.36, 0.52, 0.635, 0.73, 0.822, 0.89, 0.95, 1],
                     1: [-0.75, -0.40, -0.05, 0.18, 0.36, 0.635, 0.73, 0.822, 0.90, 1], 2: [-0.75, -0.10, 0.25, 0.635, 0.822, 0.90, 1]})
B.inside(coat, {0: [deg(x) for x in tp.sym(CO[0])], 1: [deg(x) for x in tp.sym(CO[1])], 2: [deg(x) for x in tp.sym([26, 60, 124, 180])]},
         {i: [-0.75, -0.40] for i in range(3)})
B.collar("shirt", r=1.0, z=0.007, long=0.72)
B.sleeves()
B.hands(cuff="shirt")
B.low_legs([(0.62, 0.0, 0.082, 0.085), (0.48, 0.0, 0.0790, 0.0760), (0.30, 0.0, 0.0740, 0.0750), (0.13, 0.0, 0.0700, 0.0740), (0.080, 0.002, 0.0700, 0.0765)],
           top=0.580, bare=False)
B.shoes()

if __name__ == "__main__":
    B.finish(__file__)
