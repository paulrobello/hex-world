"""person_dungarees: a woman in bib dungarees and a work shirt with rolled sleeves, her hair tied back (PRD P6;
the last figure of assets-source/refs/townsfolk ref-1; docs/kit/town-contract.md "People"). Scripted route;
parts in _townsfolk_parts.py. Kind `prop`, one slot. The shirt is the upper garment, the dungarees the lower."""
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _townsfolk as tf
import _townsfolk_parts as tp
from _townsfolk_parts import folds, gauss, ss

out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
tp.colours(skin="#eda880", skin_red="#e08264", skin_dark="#bb7854", lip="#b84a42", hair="#94683f", hair_dark="#5a3b24", hair_light="#b98a58", brow="#6b482d",
           iris="#43301f", buckle="#c9c4b4", buckle_dark="#8d897c", shoe="#38322f", shoe_dark="#1e1a18", sole="#1b1715")
B = tp.Build("person_dungarees", out, height=1.668, hip=0.855, knee=0.466, ankle=0.083, shoulder=1.300, elbow=1.030, wrist=0.812,
             sx=0.83, st=0.92, kz=0.88, ka=0.90, hand=0.90, foot=0.94, foot_x=0.086, neck=0.93)
WAIST, BIB, Z = 0.955, 1.215, B.zb

# Head: a square, open face with a firm jaw; wavy hair swept back into a low roll.
F = tp.face(tp.FEMALE, **tp.mouth(w=0.0285, z=1.5580, smile=0.0072, up=0.90, low=1.05),
            face=((0, 0.039, 1.600), (0.0605, 0.0715, 0.084)), jaw=((0.0345, 0.010, 1.568), (0.0110, 0.080, 1.5290), 0.0175, 0.0160),
            cheek=((0.0325, 0.0725, 1.6020), (0.0275, 0.0280, 0.0250)), lids=(0.0142, 0.0055, 0.0038),
            bridge=((0, 0.0990, 1.641), (0, 0.1220, 1.5990), 0.0068, 0.0080))
OPEN = [(-0.016, 1.7180), (-0.044, 1.7030), (-0.0610, 1.6680), (-0.0660, 1.6300), (-0.0670, 1.5950), (-0.0900, 1.5700), (-0.0900, 1.40),
        (0.0900, 1.40), (0.0900, 1.5700), (0.0670, 1.5950), (0.0660, 1.6300), (0.0620, 1.6640), (0.0440, 1.6920), (0.020, 1.7100)]


def hair_sdf(P):
    Q = np.stack([np.abs(P[:, 0]), P[:, 1], P[:, 2]], 1)
    d = tf.ellipsoid(P, (0, -0.004, 1.6660), (0.0900, 0.1140, 0.0980))
    d = tf.smin(d, tf.ellipsoid(P, (-0.018, 0.060, 1.7120), (0.062, 0.046, 0.032)), 0.022)
    d = tf.smin(d, tf.ellipsoid(Q, (0.071, -0.012, 1.590), (0.029, 0.048, 0.036)), 0.030)
    d = tf.smin(d, tf.ellipsoid(P, (0, -0.078, 1.588), (0.084, 0.050, 0.044)), 0.030)
    return tf.smax(d, -tp.prism(P, OPEN, 0.026, 0.010), 0.006)


def wave(P):
    x, f, z = P.T
    return (0.0034 * np.sin((z + 0.35 * f) * 150 + np.abs(x) * 20) * ss(1.700, 1.66, z)
            + 0.0030 * np.sin(np.hypot(x - 0.018, (z - 1.70) * 1.2) * 175 + f * 25) * ss(1.655, 1.69, z) * ss(0.0, 0.04, f)
            - 0.0040 * gauss(x - 0.026, 0, 0.0030) * ss(1.70, 1.715, z) * ss(-0.02, 0.03, f))


B.head(F, [tp.hair_layer(hair_sdf, along=("fall", 0.022, 0.0), wave=wave, depth=0.0026, light="hair_light")], web=0.004, top0=(66, 56, 46, 37), eye_z=1.5250, scale=(1.14, 1.04, 1.03),
       paint=dict(brow=(0.0150, 0.0485, 1.6500, 0.0050, 0.0036), cheek=0.62, iris=0.0064, shade_top=0.10))

# Shirt and bib in one surface: the bib, its straps and the waistband belong to the lower garment.
BP = [(-0.05, BIB), (0.0800, BIB), (0.0860, BIB - 0.012), (0.1040, 1.060), (0.1300, 1.010), (0.40, 0.995), (0.40, 0.70), (-0.05, 0.70)]
BB = [(-0.05, 1.120), (0.0400, 1.120), (0.0900, 1.040), (0.1300, 1.008), (0.40, 0.995), (0.40, 0.70), (-0.05, 0.70)]
STR = [(0.068, BIB - 0.030), (0.074, Z(1.39)), (0.090, Z(1.47))]
BSTR = [(0.012, 1.10), (0.050, Z(1.40)), (0.088, Z(1.47))]
PK = lambda X, z: np.maximum(np.abs(X) - 0.052, np.abs(z - 1.130) - 0.046)  # noqa: E731
BUCK = (0.069, BIB - 0.012)
VEE = lambda z: 0.038 * ss(Z(1.365), Z(1.475), z)  # noqa: E731


def bib_sd(P):
    x, f, z = P.T
    X = np.abs(x)
    front = np.maximum(-tf.sd_poly(X, z, BP), 0.0135 - tf.sd_line(X, z, STR))
    back = np.maximum(-tf.sd_poly(X, z, BB), 0.0135 - tf.sd_line(X, z, BSTR))
    return np.where(f > -0.01, front, back)


def buckle_sd(P):
    return np.where(P[:, 1] > 0, np.maximum(np.abs(np.abs(P[:, 0]) - BUCK[0]) - 0.0145, np.abs(P[:, 2] - BUCK[1]) - 0.0150), 1.0)


def torso_relief(P, phi, t):
    x, f, z = P.T
    X, fr, pf = np.abs(x), ss(0.0, 0.03, f), np.abs(phi)
    b = bib_sd(P)
    d = 0.0042 * ss(-0.0015, 0.0015, b) - 0.0010 * gauss(b, 0.0070, 0.0012)
    d += fr * (0.0026 * tf.raised(PK(x, z), 0.0018) - 0.0010 * gauss(z, 1.160, 0.0014) * (np.abs(x) < 0.052))
    bk = buckle_sd(P)
    d += 0.0036 * tf.raised(bk, 0.0014) - 0.0026 * tf.raised(bk + 0.0050, 0.0012)
    d -= fr * 0.0050 * ss(0.0, 0.004, VEE(z) - X)
    d += fr * (0.0014 * tf.raised(X - 0.0135, 0.0018) * (b < 0)) + tp.buttons(P, [(0.0, Z(1.345))], 0.0062, 0.0028)
    d += 0.0105 * gauss(np.hypot((X - 0.060) / 0.062, (z - 1.175) / 0.075), 0, 1.0) * (f > 0)
    d -= 0.0012 * gauss(z, WAIST + 0.034, 0.0016) + 0.0030 * ss(WAIST - 0.018, WAIST - 0.026, z)
    d += 0.0085 * folds(P, 0.050, 0.080, 201, 0.3) * gauss(z, 1.045, 0.060) * ss(0.5, 1.0, pf) * (z > WAIST + 0.03)
    return d + (1 - fr) * 0.0085 * folds(P, 0.110, 0.060, 221) * gauss(z, 1.21, 0.08)


def torso_paint(a, t, P, cav):
    x, f, z = P.T
    skin = np.where(f > 0, VEE(z) - np.abs(x), -1.0)
    r = tp.compose(P, cav, [(None, "upper", None), (skin, "skin", "skin_dark"), (bib_sd(P), "lower", None), (-buckle_sd(P), "buckle", "buckle_dark")])
    r.update(rough=0.80, snow=0.40 * ss(Z(1.42), Z(1.47), z), wet=0.35)
    return r


low = [(0.52, 0.1490, 0.124, 0.118, -0.008, 2.25, 1.155, 1.155, 1.155), (0.36, 0.1460, 0.112, 0.106, -0.004, 2.25, 1.045, 1.045, 1.045),
       (0.22, 0.1540, 0.113, 0.114, -0.004, 2.30, 0.965, 0.965, 0.965), (0.12, 0.1650, 0.115, 0.125, -0.005, 2.30, 0.925, 0.925, 0.925)]
CO = ([0, 14, 28, 43, 58, 91, 124, 152, 180], [0, 30, 58, 91, 124, 180], [0, 58, 91, 124, 180])
torso = B.torso(low, torso_relief, torso_paint, t0=0.12, cols=CO, weight=0.60,
                rows={0: [0.12, 0.20, 0.27, 0.34, 0.43, 0.52, 0.58, 0.635, 0.73, 0.822, 0.89, 0.95, 1], 1: [0.12, 0.35, 0.635, 0.73, 0.822, 0.90, 1], 2: [0.12, 0.635, 0.822, 0.90, 1]})
B.lips.append(tf.Lip(torso, "t", 0.12, lambda P, N: -0.012 * N, 0.012, lods=(0, 1, 2)))
B.collar("shirt", r=1.13, z=0.004, upper=True, long=1.0)
B.sleeves(short=1.066)
B.forearms(1.090, r=0.94)
B.hands()


def leg_paint(a, t, P, cav):
    r = tp.cap.paint_leg(a, t, P, cav)
    x, f, z = P.T
    turn = ss(0.142, 0.139, z)                                                         # turned-up cuffs, paler
    pocket = gauss(tf.sd_line(x, z, [(0.108, 0.985), (0.150, 0.880)]), 0, 0.0018) * (f > 0)
    r["rgb"] = (r["rgb"] * (1 + 0.16 * turn - 0.45 * gauss(z, 0.1410, 0.0020) - 0.45 * pocket)[:, None]).astype(np.float32)
    r["ao"] = 1 - (1 - r["ao"]) * ss(0.86, 0.74, z)
    return r


def cuff(q):
    r = np.zeros_like(q)
    k = 0.0050 * ss(B.ankle + 0.056, B.ankle + 0.052, q[:, 2])
    r[:, 0] = np.sign(q[:, 0] - B.foot_x) * k * np.minimum(np.abs(q[:, 0] - B.foot_x) / 0.05, 1)
    r[:, 1] = np.sign(q[:, 1]) * k * np.minimum(np.abs(q[:, 1]) / 0.05, 1)
    return r


B.trousers(wide=0.985, deep=1.02, waist=0.945, thigh=0.97, cuff=0.98, paint=leg_paint, relief=cuff)
B.shoes()

if __name__ == "__main__":
    B.finish(__file__)
