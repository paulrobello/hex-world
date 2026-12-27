"""person_cap: a townsman in a flat cap, brown jacket, waistcoat, shirt and tie (PRD P6; the walker of
assets-source/refs/townsfolk ref-2, the first figure of ref-1; docs/kit/town-contract.md "People").
Scripted route; the builder, atlas, maps and checks are in _townsfolk.py.

1.775 m to the top of the cap, 0.257 m from chin to crown (6.9 heads). Kind `prop`, one slot
`person_cap_body`. masks B is the jacket and ORM B the trousers, both neutral grey for the palette."""
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _animals as an
import _fauna as fa
import _townsfolk as tf
from lib import scene

PIECE = "person_cap"
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(PIECE)

HIP, KNEE, ANKLE, SHOULDER, SHOULDER_F, ELBOW = 0.90, 0.49, 0.085, 1.385, -0.012, 1.10
CROTCH, TROUSER_HEM = 0.742, 0.080
RIG = {"hipY": HIP, "kneeY": KNEE, "ankleY": ANKLE, "shoulderY": SHOULDER, "shoulderZ": SHOULDER_F,
       "elbowY": ELBOW, "height": 1.775, "partCodes": tf.PART_CODES,
       "frame": "runtime +z forward, +y up, +x the person's left; origin on the ground between the feet",
       "tc1": "V = (part + 0.5) / 8; U the weight of the part's top joint"}

deg = math.radians
ss, gauss = tf.smoothstep, tf.gauss
C = {k: fa.hexc(v) for k, v in {
    "skin": "#f0a87c", "skin_red": "#e58562", "skin_dark": "#c17a54", "lip": "#b96656", "hair": "#46352a",
    "hair_dark": "#2f231c", "brow": "#3b2a21", "white": "#ece7de", "iris": "#4b3527", "pupil": "#120d0a",
    "lash": "#33221b", "cap": "#6c6341", "cap_dark": "#45402a", "shirt": "#e4e0d5", "shirt_dark": "#b9b3a5",
    "tie": "#3b542a", "tie_dark": "#21381f", "vest": "#9b8058", "vest_dark": "#6f5837", "shoe": "#653d29",
    "shoe_dark": "#3c2317", "sole": "#33211a"}.items()}
GREY = np.array([0.735] * 3, np.float32)


def tone(P, scale, seed):
    return an.fbm(P, scale, seed) - 0.5


def cloth(P, cav, seed, base=None, dark=None, amp=0.17):
    """Painted cloth: broad brush tone, darker creases and paler worn edges. Grey when base is None."""
    n = len(P)
    b = np.tile(GREY, (n, 1)) if base is None else np.tile(C[base], (n, 1))
    k = 1 + amp * tone(P * np.array([1, 1, 0.35]), 0.05, seed) + amp * 1.1 * tone(P, 0.25, seed + 3)
    k = k + 0.55 * amp * tone(P * np.array([1, 1, 0.16]), 0.008, seed + 5)  # brush strokes down the cloth
    k = k - np.clip(cav * 70, 0, 0.36) + np.clip(-cav * 80, 0, 0.22)
    rgb = b * k[:, None]
    if dark is not None:
        rgb = fa.mix(rgb.astype(np.float32), C[dark], np.clip(cav * 110, 0, 0.7))
    return np.clip(rgb, 0, 1).astype(np.float32)


def folds(P, lz, lr, seed, tilt=0.0):
    """Irregular soft cloth folds in about [-0.5, 0.5]: noise stretched to lz m down and lr m round the
    body, tilted by tilt m of drop per metre forward, with ridged crests."""
    Q = np.stack([P[:, 0] / lr, P[:, 1] / lr, (P[:, 2] + tilt * P[:, 1]) / lz], 1)
    n = 0.72 * an.vnoise(Q, 1.0, seed) + 0.28 * an.vnoise(Q * 1.9, 1.0, seed + 1)
    return np.sqrt((2 * n - 1) ** 2 + 0.012) * -1.0 + 0.42


# Head.

FACE = {
    "skull": ((0, 0.004, 1.656), (0.0765, 0.106, 0.092)),
    "face": ((0, 0.039, 1.594), (0.0640, 0.0735, 0.090)),
    "nape": ((0, -0.034, 1.612), (0.056, 0.062, 0.060)),
    "jaw": ((0.0400, 0.010, 1.562), (0.0120, 0.082, 1.5290), 0.0180, 0.0165),
    "chin": ((0, 0.0965, 1.5275), (0.0210, 0.0195, 0.0170)),
    "cheek": ((0.0335, 0.0740, 1.5985), (0.0295, 0.0300, 0.0275)),
    "muzzle": ((0, 0.0860, 1.560), (0.034, 0.030, 0.027)),
    "neck": ((0, -0.020, 1.43), (0, -0.010, 1.56), 0.0560, 0.0480),
    "brow": ((0.000, 0.1035, 1.6530), (0.044, 0.0890, 1.6535), 0.0115, 0.0100),
    "socket": ((0.0335, 0.1200, 1.6335), (0.0175, 0.0165, 0.0105)),
    "bridge": ((0, 0.1010, 1.641), (0, 0.1260, 1.5960), 0.0084, 0.0102),
    "tip": ((0, 0.1290, 1.5945), (0.0118, 0.0122, 0.0110)),
    "ala": ((0.0120, 0.1190, 1.5895), (0.0078, 0.0110, 0.0076)),
    "nostril": ((0.0066, 0.1255, 1.5800), (0.0038, 0.0056, 0.0036)),
    "lip_up": ((0, 0.1172, 1.5610), (0.029, 0.0995, 1.5645), 0.0048, 0.0022),
    "lip_low": ((0, 0.1146, 1.5520), (0.024, 0.1012, 1.5582), 0.0050, 0.0026),
    "mouth": ((0, 0.1235, 1.5572), (0.033, 0.0995, 1.5642), 0.0006, 0.0008),
    "eye": ((0.0325, 0.0925, 1.6335), 0.0130),
    "lids": (0.0142, 0.0052, 0.0037),
}
HAIR = [(0.054, 1.70), (0.054, 1.667), (0.046, 1.645), (0.038, 1.626), (0.028, 1.620), (0.014, 1.622),
        (0.012, 1.640), (-0.016, 1.640), (-0.020, 1.612), (-0.039, 1.588), (-0.072, 1.571), (-0.16, 1.566),
        (-0.16, 1.78), (0.054, 1.78)]


def hair_mask(P, w=0.0015):
    sd = tf.sd_poly(P[:, 1] + 0.004 * tone(P, 0.02, 5), P[:, 2], HAIR)
    return ss(w, -w, sd)


def strands(P):
    """Combed locks: noise drawn out down and back, about [-0.5, 0.5]."""
    along = 0.80 * P[:, 2] - 0.60 * P[:, 1]
    across = 0.60 * P[:, 2] + 0.80 * P[:, 1]
    Q = np.stack([P[:, 0] / 0.006, across / 0.0045, along / 0.030], 1)
    return 0.6 * an.vnoise(Q, 1.0, 9) + 0.4 * an.vnoise(Q * 2.1, 1.0, 10) - 0.5


def hair_relief(P):
    m = hair_mask(P, 0.004)
    return m * (0.0030 + 0.0022 * strands(P))


# FACE, HAIR and the face paint are in the sculpt's coordinates; the finished head is wider (ref-1: 0.215 m
# across the ears) and a little taller, pinned at the top of the cap.
HEAD_SCALE = (1.17, 1.08, 1.08)
head = tf.Head(tf.face_sdf(FACE), (0, 0.012, 1.612), deg(48), 1.435, lambda a: 0.058 - 0.030 * np.cos(a),
               relief=hair_relief, scale=HEAD_SCALE, pin=(0, 0, 1.7735))


def paint_head(a, t, P, cav):
    n, P = len(P), head.features(P)
    X, f, z = np.abs(P[:, 0]), P[:, 1], P[:, 2]
    rgb = np.tile(C["skin"], (n, 1))
    rgb = fa.mix(rgb, C["skin_red"], np.clip(
        0.62 * gauss(X, 0.044, 0.021) * gauss(z, 1.594, 0.021) * (f > 0.03)
        + 0.55 * gauss(X, 0, 0.017) * gauss(z, 1.588, 0.012) * (f > 0.118)
        + 0.22 * gauss(X, 0, 0.022) * gauss(z, 1.520, 0.014) * (f > 0.05)
        + 0.18 * (0.5 + tone(P, 0.05, 21)), 0, 1))
    rgb = fa.mix(rgb, C["skin_dark"], np.clip(cav * 80, 0, 0.30) * (1 - gauss(X, 0, 0.022) * gauss(z, 1.543, 0.010)) + 0.40 * ss(1.512, 1.488, z) * (f > -0.02)
                 + 0.16 * ss(0.045, 0.075, X) * ss(1.60, 1.55, z))
    rgb *= (1 + 0.05 * tone(P * np.array([1, 1, 0.4]), 0.012, 31))[:, None]
    rough = np.full(n, 0.55, np.float32)
    front = f > 0.07
    # Lips.
    q = np.clip(X / 0.0300, 0, 1)
    top = 1.5640 + 0.0016 * q ** 1.6 - 0.0008 * gauss(X, 0, 0.004)
    bot = 1.5490 + 0.0146 * q ** 1.9
    lip = ss(-0.0007, 0.0007, top - z) * ss(-0.0009, 0.0009, z - bot) * ss(1.02, 0.95, X / 0.0300) * front
    rgb = fa.mix(rgb, C["lip"], 0.75 * lip)
    line = gauss(z, 1.5572 + 0.0070 * (X / 0.033) ** 1.8, 0.0011) * ss(0.0352, 0.0318, X) * front
    rgb = fa.mix(rgb, C["skin_dark"] * 0.55, 0.85 * line)
    rough -= 0.12 * lip
    # Nostrils.
    nos = np.linalg.norm((P * np.array([0, 1, 1]) + np.stack([X, 0 * X, 0 * X], 1)
                          - np.array([0.0066, 0.1245, 1.5825])) / np.array([0.0040, 0.0075, 0.0035]), axis=1)
    rgb = fa.mix(rgb, np.array([0.30, 0.15, 0.12], np.float32), 0.85 * ss(1.15, 0.8, nos))
    # Eyes: white, iris looking ahead, lash line, crease.
    ec = FACE["eye"][0]
    up, low = tf.lid_lines(FACE, X)
    w = FACE["lids"][0]
    opening = np.minimum(up - z, z - low)
    inw = ss(1.0, 0.96, np.abs(X - ec[0]) / w) * front
    eye = ss(-0.0004, 0.0004, opening) * inw
    ew = fa.mix(np.tile(C["white"], (n, 1)), C["skin_dark"], 0.35 * ss(0.0030, 0.0, up - z)
                + 0.25 * ss(0.7, 1.0, np.abs(X - ec[0]) / w))
    round_ = HEAD_SCALE[0] / HEAD_SCALE[2]
    d = np.hypot((X - ec[0] + 0.0004) * round_, z - ec[2] - 0.0007)
    ew = fa.mix(ew, C["iris"], ss(0.0056, 0.0050, d))
    ew = fa.mix(ew, C["pupil"], np.maximum(ss(0.0027, 0.0021, d), 0.8 * gauss(d, 0.0054, 0.0005)))
    glint = np.hypot(P[:, 0] * np.sign(P[:, 0]) - ec[0] - np.sign(P[:, 0]) * 0.0016, z - ec[2] - 0.0024)
    ew = fa.mix(ew, np.array([1, 1, 1], np.float32), 0.9 * ss(0.0012, 0.0007, glint))
    rgb = fa.mix(rgb, ew, eye)
    rough = np.where(eye > 0.5, 0.22, rough)
    lash = gauss(z, up + 0.0005, 0.0010) * inw
    rgb = fa.mix(rgb, C["lash"], 0.92 * lash)
    rgb = fa.mix(rgb, C["skin_dark"] * 0.8, 0.45 * gauss(z, low - 0.0004, 0.0008) * inw
                 + 0.45 * gauss(z, up + 0.0040, 0.0011) * ss(1.1, 0.8, np.abs(X - ec[0]) / w) * front)
    # Eyebrows: thick inside, tapering out and down.
    s = np.clip((X - 0.0150) / 0.0345, 0, 1)
    mid = 1.6497 + 0.0052 * np.sin(np.pi * np.clip(s * 0.85 + 0.12, 0, 1)) - 0.0020 * s
    half = 0.0046 * (1 - 0.60 * s) + 0.0005 * tone(P, 0.004, 41)
    br = ss(0.0010, -0.0006, np.abs(z - mid) - half) * ss(0.0140, 0.0160, X) * ss(0.0500, 0.0485, X) * front
    rgb = fa.mix(rgb, C["brow"], 0.90 * br)
    # Hair.
    h = hair_mask(P)
    st = strands(P) + 0.5
    hc = fa.mix(np.tile(C["hair_dark"], (n, 1)), C["hair"], np.clip(0.10 + 0.95 * st + 0.3 * tone(P, 0.03, 8), 0, 1))
    rgb = fa.mix(rgb, hc, h)
    rough = rough + (0.62 - rough) * h
    shade = 1 - 0.38 * ss(1.640, 1.672, z) - 0.30 * ss(1.50, 1.47, z) - 0.35 * ss(1.15, 0.8, nos)
    return {"rgb": np.clip(rgb, 0, 1).astype(np.float32), "rough": rough, "snow": 0.05, "wet": 0.25, "ao": shade}


def head_motion(a, t, P):
    return np.full(len(P), tf.HEAD), ss(1.455, 1.510, P[:, 2])


# Rows of the face by the height they follow at the front, as elevations from the head's centre.
FRONT_EL = [48, 22, 15.5, 10, 3, -2.5, -6, -10, -13.8, -17.5, -23, -27.2, -31, -36.5, -43.5, -53, -65, -80]
FRONT_EL1 = [48, 21, 11, 2, -7.5, -11.5, -18, -27, -36, -44, -56, -80]


def head_rows(front, side, back):
    def rows(a):
        d = abs(math.degrees(a))
        els = front if d < 40 else side if d < 112 else back
        tt = [head.t_of(a, deg(e)) for e in els[:-1]]
        return [0.0] + [x for x in tt[1:] if 0.02 < x < 0.985] + [1.0]
    return rows


half = [5.5, 11.5, 21, 31, 42, 57, 76, 98, 125, 152]
charts, lips = [], []
sym = lambda h: sorted([-x for x in h] + [0] + h)  # noqa: E731
charts.append(tf.Chart(
    "head", head.surf, (-math.pi, math.pi), (0, 1),
    {0: [deg(x) for x in [-180] + sym(half) + [180]],
     1: [deg(x) for x in [-180] + sym([7, 15, 27, 48, 78, 110, 145]) + [180]],
     2: [deg(x) for x in [-180, -110, -65, -25, 0, 25, 65, 110, 180]]},
    {0: head_rows(FRONT_EL, [48, 17, 7.5, -6, -18, -29, -40, -52, -80], [48, 14, -8, -26, -80]),
     1: head_rows(FRONT_EL1, [48, 12, -10, -28, -46, -80], [48, 0, -24, -80]),
     2: lambda a: [0, 0.45, 1] if abs(a) > 1.2 else [0, 0.28, 0.45, 0.58, 1]},
    head_motion, paint_head, weight=1.0, group="head", eps=(deg(2.2), 0.012),
    density_a=lambda a: 0.42 + 0.58 * ss(deg(80), deg(48), np.abs(a))))


# Ears.

def ear_surf(a, t):
    a, t = np.asarray(a, float), np.asarray(t, float)
    r = np.minimum(t, 1.0)
    ca, sa = np.cos(a), np.sin(a)
    # Outline: a taller, rounder top and a narrow lobe; a = 0 up, +90 deg to the back.
    hgt = np.where(ca > 0, 0.0320, 0.0320)
    wid = np.where(sa > 0, 0.0220, 0.0145) * (1 + 0.24 * ca)
    dz, df = r * hgt * ca, -r * wid * sa
    back = np.maximum(t - 1.0, 0) / 0.5
    f, z = 0.001 + df - 0.10 * dz, 1.6170 + dz
    stand = 0.0040 + 0.36 * np.clip(-(df - 0.013), 0, None)
    rim = gauss(r, 0.86, 0.13) * 0.0052 * ss(-1.0, -0.2, ca + 0.4 * sa)
    antihelix = 0.0030 * gauss(r, 0.52, 0.12) * ss(-0.3, 0.5, sa)
    bowl = -0.0075 * ss(0.50, 0.12, r)
    tragus = 0.0045 * gauss(df, 0.0105, 0.0040) * gauss(dz, -0.004, 0.006)
    lobe = 0.0020 * gauss(dz, -0.026, 0.008)
    side = 0.0715 - 0.10 * np.clip(-f, 0, 1) - 0.25 * np.clip(f, 0, 1)
    x = side + stand + rim + antihelix + bowl + tragus + lobe
    x = x + (side - 0.006 - x) * ss(0, 1, back)
    f = f + 0.0020 * np.sin(np.pi * np.clip(back, 0, 1)) * sa * -1 + back * 0.10 * wid * sa
    return head.place(np.stack([x, f, z - back * 0.08 * hgt * ca], 1))


def paint_ear(a, t, P, cav):
    rgb = np.tile(C["skin"], (len(P), 1))
    rgb = fa.mix(rgb, C["skin_red"], 0.35 + 0.30 * gauss(t, 0.9, 0.2))
    rgb = fa.mix(rgb, C["skin_dark"], np.clip(cav * 260, 0, 0.65) + 0.45 * ss(0.35, 0.05, t))
    return {"rgb": rgb, "rough": 0.55, "snow": 0.05, "wet": 0.25}


charts.append(tf.Chart("ear", ear_surf, (0, tf.TAU), (0, 1.5),
                       {0: tf.ring_cols(12), 1: tf.ring_cols(6)}, {0: [0, 0.55, 0.9, 1.5], 1: [0, 0.95, 1.5]},
                       tf.const_motion(tf.HEAD), paint_ear, weight=0.95, mirror=True, group="head",
                       facing=(1, 0, 0), eps=(0.2, 0.08)))


# Cap: meridians of (reach, height) at the front, side and back.

CAP_T = [0, 0.10, 0.20, 0.30, 0.38, 0.50, 0.66, 0.82, 1.0]
CAP = {"front": ([0.108, 0.162, 0.1870, 0.1870, 0.1770, 0.1740, 0.1290, 0.0740, 0.0],
                 [1.6639, 1.6623, 1.6655, 1.6741, 1.6800, 1.6930, 1.7270, 1.7570, 1.7735]),
       "side": ([0.0745, 0.0920, 0.1040, 0.1135, 0.1215, 0.1290, 0.1130, 0.0690, 0.0],
                [1.6531, 1.6500, 1.6490, 1.6560, 1.6690, 1.7000, 1.7370, 1.7620, 1.7735]),
       "back": ([0.0886, 0.1070, 0.1140, 0.1180, 0.1200, 0.1220, 0.1110, 0.0720, 0.0],
                [1.6326, 1.6272, 1.6239, 1.6282, 1.6400, 1.6860, 1.7330, 1.7610, 1.7735])}


def cap_surf(a, t):
    a, t = np.asarray(a, float), np.asarray(t, float)
    v = {k: tf.pchip(CAP_T, np.array(CAP[k]).T, t) for k in CAP}
    c, s = np.cos(a), np.sin(a)
    long_ = np.where((c > 0)[:, None], v["front"], v["back"])
    e = 2.35
    r = ((np.abs(s) / np.maximum(v["side"][:, 0], 1e-6)) ** e + (np.abs(c) / np.maximum(long_[:, 0], 1e-6)) ** e) ** (-1 / e)
    # The peak is a shield: it holds its height across the brow, then climbs to the side hem.
    wl = np.where(c > 0, ss(0.10, 0.92, c), c * c)
    z = v["side"][:, 1] * (1 - wl) + long_[:, 1] * wl
    r = np.where(t >= 1 - 1e-9, 0.0, r)
    # Soft crown: a pinch behind the peak, a sag to the back, light creases.
    x, f = r * s, r * c
    body = ss(0.42, 0.55, t) * ss(1.0, 0.85, t)
    z = z + body * (0.0030 * np.sin(f * 60 + np.abs(x) * 26) * ss(0.02, 0.10, f)
                    - 0.0030 * gauss(f, 0.10, 0.020) * gauss(np.abs(x), 0.055, 0.03)
                    + 0.0022 * np.sin(np.abs(x) * 70 - f * 40) * ss(0.05, 0.1, np.abs(x)))
    z = z - 0.0012 * gauss(x, 0, 0.0025) * body * (f < 0.12)  # centre seam
    return np.stack([x, f, z], 1)


def paint_cap(a, t, P, cav):
    rgb = cloth(P, cav, 61, "cap", "cap_dark", 0.16)
    rgb = fa.mix(rgb, C["cap_dark"], 0.55 * ss(0.14, 0.06, t) + 0.55 * gauss(t, 0.385, 0.018) * (np.cos(a) > 0.25)
                 + 0.18 * ss(1.70, 1.66, P[:, 2]))
    return {"rgb": rgb, "rough": 0.80, "snow": 0.55 * ss(1.69, 1.75, P[:, 2]), "wet": 0.35}


charts.append(tf.Chart("cap", cap_surf, (-math.pi, math.pi), (0, 1),
                       {0: [deg(x) for x in [-180] + sym([12, 25, 39, 53, 70, 88, 108, 131, 156]) + [180]],
                        1: [deg(x) for x in [-180] + sym([17, 38, 65, 100, 140]) + [180]],
                        2: [deg(x) for x in [-180, -135, -90, -45, 0, 45, 90, 135, 180]]},
                       {0: lambda a: [0, 0.20, 0.30, 0.39, 0.51, 0.63, 0.75, 0.87, 1] if abs(a) < 1.3 else [0, 0.20, 0.34, 0.44, 0.53, 0.64, 0.75, 0.87, 1],
                        1: [0.10, 0.25, 0.39, 0.55, 0.78, 1], 2: [0.2, 0.5, 0.80, 1]},
                       tf.const_motion(tf.HEAD), paint_cap, weight=0.72, group="head", eps=(deg(4), 0.02)))


# Jacket. Stations: key, half width, front, back, centre f, exponent, z at the side, front and back.

coat = tf.Coat([
    (0.00, 0.2160, 0.128, 0.140, -0.004, 2.35, 0.768, 0.762, 0.768),
    (0.10, 0.2110, 0.128, 0.138, -0.004, 2.35, 0.840, 0.838, 0.840),
    (0.24, 0.2010, 0.126, 0.128, -0.004, 2.35, 0.950, 0.950, 0.950),
    (0.36, 0.1910, 0.122, 0.116, -0.006, 2.35, 1.050, 1.050, 1.050),
    (0.52, 0.1900, 0.126, 0.122, -0.008, 2.35, 1.180, 1.180, 1.180),
    (0.64, 0.1930, 0.128, 0.130, -0.012, 2.40, 1.275, 1.285, 1.280),
    (0.74, 0.1960, 0.118, 0.130, -0.016, 2.45, 1.365, 1.370, 1.375),
    (0.82, 0.1900, 0.096, 0.118, -0.018, 2.40, 1.451, 1.430, 1.450),
    (0.89, 0.1480, 0.082, 0.102, -0.020, 2.20, 1.474, 1.452, 1.496),
    (0.95, 0.1060, 0.079, 0.094, -0.018, 2.05, 1.493, 1.464, 1.528),
    (1.00, 0.0900, 0.077, 0.086, -0.016, 2.00, 1.504, 1.470, 1.543),
])
EDGE_T = [0.0, 0.035, 0.08, 0.16, 0.30, 0.50, 0.64, 0.76, 0.86, 0.93, 1.0]
EDGE_X = [0.094, 0.066, 0.052, 0.046, 0.043, 0.043, 0.050, 0.061, 0.069, 0.0720, 0.0700]
A0, AD = deg(18), deg(100)
BUTTONS = [(-0.062, z) for z in (1.135, 1.045, 0.955)]
LAPEL = [(0.040, 1.150), (0.108, 1.335), (0.124, 1.372), (0.092, 1.378), (0.098, 1.408), (0.082, 1.450), (0.02, 1.50),
         (0.02, 1.15)]


def round_hole(a, t):
    """Moves the corners of the armhole's rectangle in, so its edge is a round loop on the coat."""
    m = np.minimum(a, tf.TAU - a)
    u, w = (m - deg(91)) / deg(33), (t - 0.7285) / 0.0935
    k = 0.27 * gauss(np.abs(u), 1, 0.62) * gauss(np.abs(w), 1, 0.62)
    m = m - deg(33) * u * k
    return np.where(a <= math.pi, m, tf.TAU - m), t - 0.0935 * w * k


def coat_phi(a, t):
    e = coat.phi_of_x(np.interp(t, EDGE_T, tf.pchip(EDGE_T, EDGE_X, np.array(EDGE_T))), t)
    m = np.minimum(a, tf.TAU - a)
    phi = m + (e - A0) * np.clip((AD - m) / (AD - A0), 0, 1)
    return np.where(a <= math.pi, phi, tf.TAU - phi)


def coat_relief(P, phi, t):
    x, f, z = P.T
    X = np.abs(x)
    fr = ss(0.0, 0.03, f)
    d = np.zeros(len(P))
    # Lapels and collar: pressed cloth lying on the front, the collar running on round the neck.
    sd = tf.sd_poly(X, z, LAPEL)
    d += fr * 0.0060 * tf.raised(sd, 0.0028) * (1 - 0.35 * ss(0.0, 0.05, -sd))
    # The gorge: the seam where the collar meets the lapel, running in from the notch.
    d -= fr * 0.0032 * gauss(tf.sd_line(X, z, [(0.095, 1.376), (0.060, 1.398)]), 0, 0.0022)
    d += (1 - fr) * 0.0055 * ss(0.874, 0.884, t)
    # Front edge seam.
    ed = X - tf.pchip(EDGE_T, EDGE_X, t)
    d -= fr * 0.0010 * gauss(ed, 0.0085, 0.0014) * (z < 1.14)
    # Flap pockets, breast pocket (wearer's left), buttons (right), holes (left).
    for s in (1, -1):
        q = np.degrees(phi if s > 0 else tf.TAU - phi)
        u = (q - 58) / 57.3 * 0.17
        fl = np.maximum(np.abs(u) - 0.056, np.abs(z - 0.925 + 0.05 * u) - 0.0235)
        d += 0.0050 * tf.raised(fl, 0.0022)
        d -= 0.0024 * gauss(z, 0.9510 - 0.05 * u, 0.0022) * ss(0.060, 0.054, np.abs(u))
    bp = np.maximum(np.abs(x - 0.121) - 0.031, np.abs(z - 1.262 - 0.10 * (x - 0.121)) - 0.0095)
    d += fr * 0.0034 * tf.raised(bp, 0.0022)
    for bx, bz in BUTTONS:
        r = np.hypot(x - bx, z - bz)
        d += fr * (0.0052 * ss(0.0098, 0.0078, r) - 0.0014 * ss(0.0052, 0.0036, r) - 0.0014 * gauss(r, 0.0115, 0.0016))
        h = np.hypot(np.maximum(np.abs(x + bx) - 0.0065, 0), z - bz)
        d -= fr * 0.0022 * ss(0.0022, 0.0008, h)
    # Seams: centre back and side; drape.
    back = ss(-0.03, -0.06, f)
    d -= back * 0.0014 * gauss(x, 0, 0.0020) * (t < 0.87)
    d -= 0.0012 * gauss(np.degrees(np.minimum(phi, tf.TAU - phi)), 128, 0.9) * (z < 1.27)
    low = ss(1.02, 0.80, z)
    pf = np.minimum(phi, tf.TAU - phi)
    d += low * 0.0036 * np.sin(pf * 4.1 + 0.7) * ss(0.35, 0.9, pf)
    d += 0.0085 * folds(P, 0.050, 0.110, 201, 0.25) * gauss(z, 1.045, 0.085) * ss(0.45, 1.0, pf)
    d += 0.0060 * folds(P, 0.120, 0.060, 211, 0.5) * ss(1.02, 0.90, z) * ss(0.5, 1.0, pf)
    pull = gauss(z - 1.05 - 0.45 * (X - 0.06), 0, 0.012) + 0.7 * gauss(z - 1.10 - 0.5 * (X - 0.06), 0, 0.010)
    d += fr * 0.0020 * pull * ss(0.075, 0.10, X) * ss(0.185, 0.14, X)
    d += back * 0.0090 * folds(P, 0.110, 0.060, 221) * gauss(z, 1.31, 0.10) * ss(0.02, 0.06, X)
    # Round the hem edge.
    d -= 0.0030 * ss(0.012, 0.0, t)
    return d


def coat_surf(a, t):
    a, t = round_hole(np.asarray(a, float), np.asarray(t, float))
    phi = coat_phi(a, t)
    P = coat.at(phi, t)
    c = pchip_c(t)
    r = (P - c) * np.array([1, 1, 0])
    r /= np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-9)
    up = ss(0.78, 0.92, t)[:, None]
    n = r * (1 - 0.55 * up) + np.array([0, 0, 1]) * up
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    return P + n * coat_relief(P, phi, t)[:, None]


def pchip_c(t):
    v = tf.pchip(coat.k, coat.v, t)
    return np.stack([0 * t, v[:, 3], v[:, 5]], 1)


def coat_motion(a, t, P):
    u = ss(0.965, 0.800, P[:, 2])
    u = np.where(P[:, 2] < 0.80, 1.0, u)
    return np.where(u > 0, tf.HEM, tf.BODY), u


def paint_coat(a, t, P, cav):
    rgb = cloth(P, cav, 71)
    z = P[:, 2]
    rgb = rgb * (1 + 0.05 * ss(1.25, 1.45, z) - 0.05 * ss(0.95, 0.78, z))[:, None].astype(np.float32)
    pit = np.hypot((np.degrees(np.minimum(a, tf.TAU - a)) - 91) / 30, (z - 1.275) / 0.05)
    return {"rgb": rgb, "rough": 0.74, "upper": 1.0, "snow": 0.45 * ss(1.40, 1.47, z), "wet": 0.35,
            "ao": 1 - 0.30 * ss(1.4, 0.5, pit)}


HOLE_A, HOLE_T = (deg(58), deg(124)), (0.635, 0.822)


def in_hole(a, t):
    m = min(a, tf.TAU - a)
    return HOLE_A[0] < m < HOLE_A[1] and HOLE_T[0] < t < HOLE_T[1]


csym = lambda h: [deg(x) for x in h] + [tf.TAU - deg(x) for x in h[::-1] if x != 180]  # noqa: E731
charts.append(tf.Chart("coat", coat_surf, (A0, tf.TAU - A0), (0, 1),
                       {0: csym([18, 30, 43, 58, 91, 124, 152, 180]), 1: csym([18, 30, 43, 58, 91, 124, 180]),
                        2: csym([18, 58, 91, 124, 180])},
                       {0: [0, 0.035, 0.10, 0.20, 0.36, 0.50, 0.635, 0.73, 0.822, 0.89, 0.95, 1],
                        1: [0, 0.10, 0.36, 0.635, 0.73, 0.822, 0.90, 1], 2: [0, 0.30, 0.635, 0.822, 0.90, 1]},
                       coat_motion, paint_coat, weight=0.50, skip=in_hole, eps=(deg(4), 0.012)))
lips.append(tf.Lip(charts[-1], "t", 0.0, lambda P, N: -0.014 * N + np.array([0, 0, 0.004]), 0.012, lods=(0, 1)))
for lc in ([deg(x) for x in (18, 30, 43, 58, 91, 124)], [tf.TAU - deg(x) for x in (124, 91, 58, 43, 30, 18)]):
    lips.append(tf.Lining(charts[-1], lc, [0, 0.10, 0.20], 0.005))
for at, st in ((A0, deg(1.5)), (tf.TAU - A0, -deg(1.5))):
    lips.append(tf.Lip(charts[-1], "a", at, lambda P, N: -0.022 * N, st, rng=(0, 1), lods=(0, 1)))
    # LOD2's shirt front is one flat panel, farther behind the edge.
    lips.append(tf.Lip(charts[-1], "a", at, lambda P, N: -0.055 * N, st, rng=(0, 1), lods=(2,)))
lips.append(tf.Lip(charts[-1], "t", 1.0, lambda P, N: np.array([1, 1, 0]) * (np.array([0, -0.016, 0]) - P) * 0.26 - np.array([0, 0, 0.016]),
                   -0.012, lods=(0,)))


# Sleeves.

SL = [  # t, cx, cf, cz, forward radius, side radius, exponent
    (0.00, 0.1780, -0.014, 1.366, 0.0720, 0.0820, 2.3),
    (0.05, 0.2045, -0.012, 1.3635, 0.0715, 0.0777, 2.3),
    (0.095, 0.2205, -0.012, 1.3515, 0.0700, 0.0694, 2.3),
    (0.145, 0.2315, -0.012, 1.3325, 0.0670, 0.0581, 2.2),
    (0.22, 0.2408, -0.012, 1.2960, 0.0625, 0.0479, 2.1),
    (0.36, 0.2560, -0.012, 1.200, 0.0575, 0.0540, 2.1),
    (0.53, 0.2770, -0.012, 1.100, 0.0545, 0.0525, 2.1),
    (0.70, 0.2850, -0.008, 1.000, 0.0520, 0.0495, 2.1),
    (0.92, 0.2900, -0.002, 0.885, 0.0465, 0.0445, 2.1),
    (0.965, 0.2905, -0.001, 0.866, 0.0455, 0.0435, 2.1),
    (1.00, 0.2905, -0.001, 0.876, 0.0330, 0.0300, 2.1)]


def sleeve_relief(a, t, P):
    z = P[:, 2]
    inner = 0.5 + 0.5 * np.cos(a - deg(20))  # deepest at the crook, on the front
    d = 0.0170 * folds(P, 0.034, 0.080, 301, 0.45) * gauss(z, 1.100, 0.050) * (0.45 + 0.55 * inner)
    d += 0.0110 * folds(P, 0.050, 0.070, 311, -0.6) * gauss(z, 0.965, 0.065)
    d += 0.0120 * folds(P, 0.060, 0.080, 321, 0.9) * gauss(z, 1.235, 0.060)
    d -= 0.0010 * gauss(t, 0.034, 0.007)                          # armhole seam
    d += 0.0012 * gauss(t, 0.060, 0.018)
    d -= 0.0012 * gauss(t, 0.925, 0.006)                          # cuff hem
    for zz in (0.900, 0.917, 0.934):                              # cuff buttons, at the back
        r = np.hypot((a - deg(200)) * 0.040, z - zz)
        d += 0.0026 * ss(0.0062, 0.0046, r)
    return d * ss(0.99, 0.965, t)


sleeve = tf.Tube(SL, tf.bent_axes([(0, 3), (0.05, 10.0), (0.095, 21.6), (0.145, 35.2), (0.22, 57.1), (0.36, 84), (0.6, 85), (1, 86)]),
                 sleeve_relief)


def arm_motion(a, t, P):
    return np.full(len(P), tf.ARM_L), np.clip(t / 0.135, 0, 1)


def paint_sleeve(a, t, P, cav):
    under = ss(0.1, 0.8, -np.sin(a))
    return {"rgb": cloth(P, cav, 81), "rough": 0.74, "upper": 1.0, "flat": ss(0.075, 0.05, t),
            "ao": 1 - 0.30 * under * ss(0.26, 0.05, t),
            "snow": 0.35 * ss(1.38, 1.44, P[:, 2]), "wet": 0.35}


def armhole(acc, lod, mir):
    s = -1 if mir else 1
    return tf.boundary_loop(acc, "torso", lambda p: s * p[0] > 0.13 and 1.24 < p[2] < 1.47)


T_ELB = lambda z: float(np.interp(-z, [-s[3] for s in SL[3:10]], [s[0] for s in SL[3:10]]))  # noqa: E731
charts.append(tf.Chart("sleeve", sleeve.surf, (0, tf.TAU), (0, 1),
                       {0: tf.ring_cols(8), 1: tf.ring_cols(7), 2: tf.ring_cols(4)},
                       {0: [0.05, 0.095, 0.145, 0.23, T_ELB(1.145), T_ELB(1.10), T_ELB(1.055), 0.74, 0.965, 1],
                        1: [0.05, 0.10, 0.17, T_ELB(1.145), T_ELB(1.10), T_ELB(1.055), 0.965], 2: [0.10, T_ELB(1.145), T_ELB(1.055), 0.965]},
                       arm_motion, paint_sleeve, weight=0.52, mirror=True, group="arm", loop=armhole,
                       eps=(deg(8), 0.014)))


# Hands: relaxed, the palm to the thigh and turned a little back, the thumb forward.

HS = 1.08                                                                   # hand size
WR = np.array([0.2900, 0.000, 0.8720])
HD = np.array([0.02, 0.10, -1.0]) / np.linalg.norm([0.02, 0.10, -1.0])      # along the hand
HP = np.array([-1.0, -0.72, 0.0])
HP = (HP - HD * (HP @ HD)) / np.linalg.norm(HP - HD * (HP @ HD))            # out of the palm
HW = np.cross(HD, HP)
HW = HW if HW[1] > 0 else -HW                                               # toward the thumb


def hand_at(s, w, p):
    return WR + (HD * s + HW * w + HP * p) * HS


PALM = [(0, -0.020, 0.0, 0.0, 0.0255, 0.0195), (1, 0.006, 0.0, 0.0, 0.0265, 0.0190), (2, 0.032, 0.002, 0.001, 0.0350, 0.0185),
        (3, 0.060, 0.001, 0.002, 0.0405, 0.0155), (4, 0.080, -0.001, 0.0030, 0.0370, 0.0112), (4.5, 0.091, -0.002, 0.0040, 0.0310, 0.0060),
        (5, 0.096, -0.002, 0.006, 0.0, 0.0)]


def palm_relief(a, t, P):
    w = (P - WR) @ HW / HS
    s = (P - WR) @ HD / HS
    backside = ss(0.0, -0.6, np.sin(a))
    d = np.zeros(len(P))
    for wk in (0.0270, 0.0090, -0.0090, -0.0260):
        d += backside * (0.0032 * gauss(np.hypot((w - wk), (s - 0.084) * 0.8), 0, 0.0070)
                         + 0.0011 * gauss(w - wk * (0.55 + 0.45 * s / 0.09), 0, 0.0028) * ss(0.02, 0.05, s) * ss(0.095, 0.08, s))
    front_ = ss(0.0, 0.6, np.sin(a))
    d += front_ * (0.0050 * gauss(np.hypot(w - 0.020, (s - 0.035) * 0.6), 0, 0.016) - 0.0030 * gauss(np.hypot(w, s - 0.055), 0, 0.016))
    return d


palm = tf.Tube([(k, *hand_at(s, w, p), rw * HS, rp * HS, 2.3) for k, s, w, p, rw, rp in PALM],
               lambda t: (np.broadcast_to(HW, (len(t), 3)), np.broadcast_to(HP, (len(t), 3))), palm_relief)


def skin_hand(P, cav, extra=0.0):
    rgb = np.tile(C["skin"], (len(P), 1))
    rgb = fa.mix(rgb, C["skin_red"], np.clip(0.18 + extra + 0.3 * tone(P, 0.03, 15), 0, 1))
    rgb = fa.mix(rgb, C["skin_dark"], np.clip(cav * 260, 0, 0.6))
    return (rgb * (1 + 0.05 * tone(P, 0.01, 17))[:, None]).astype(np.float32)


def paint_palm(a, t, P, cav):
    w, s = (P - WR) @ HW / HS, (P - WR) @ HD / HS
    kn = sum(gauss(np.hypot(w - wk, s - 0.084), 0, 0.007) for wk in (0.0270, 0.0090, -0.0090, -0.0260)) * (np.sin(a) < 0)
    rgb = skin_hand(P, cav, 0.35 * kn)
    cuff = ss(0.012, 0.0095, s)
    rgb = fa.mix(rgb, C["shirt"], cuff)
    return {"rgb": rgb, "rough": 0.56 + 0.2 * cuff, "snow": 0.0, "wet": 0.25,
            "ao": 1 - 0.30 * ss(0.020, 0.004, s) - 0.22 * ss(0.060, 0.085, s) * (np.sin(a) > 0)}


charts.append(tf.Chart("palm", palm.surf, (0, tf.TAU), (0, 5), {0: tf.ring_cols(8), 1: tf.ring_cols(6), 2: tf.ring_cols(4)},
                       {0: [0, 2, 3, 4, 5], 1: [0, 3, 4, 5], 2: [0, 4.4]}, tf.const_motion(tf.ARM_L), paint_palm, weight=0.95,
                       mirror=True, group="hand", eps=(0.25, 0.2)))


def finger(name, s, w, p, d, pal, ln, bends, rad, share=None, cols=6):
    rows, axes = tf.curled(hand_at(s, w, p), d, pal, [x * HS for x in ln], bends, [x * HS for x in rad])
    n = len(ln)
    joints = np.array([0.0, *range(1, n)])

    def relief(a, t, P):
        back = ss(-0.2, 0.6, np.sin(a) * bend_side)
        d_ = np.zeros(len(P))
        for j in joints[1:]:
            d_ += 0.0011 * gauss(t, j, 0.16) * back - 0.0008 * gauss(t, j, 0.05)
        nail = ss(0.95, 0.75, np.hypot((np.cos(a)) / 0.62, (t - (n - 0.12)) / 0.42)) * back
        return d_ * ss(n + 0.8, n + 0.3, t) - 0.0008 * nail

    tube = tf.Tube(rows, axes, relief)
    # Which side of the ring is the back of the finger.
    probe = tube.axes(np.array([0.5]))[1][0]
    bend_side = -1.0 if probe @ HP > 0 else 1.0

    def paint(a, t, P, cav):
        rgb = skin_hand(P, cav, 0.25 * ss(n - 0.8, n, t) + 0.25 * sum(gauss(t, j, 0.2) for j in joints[1:]))
        nail = ss(0.98, 0.85, np.hypot(np.cos(a) / 0.62, (t - (n - 0.12)) / 0.42)) * (np.sin(a) * bend_side > 0)
        rgb = fa.mix(rgb, np.array([0.90, 0.72, 0.63], np.float32), 0.75 * nail)
        return {"rgb": rgb, "rough": 0.56 - 0.14 * nail, "snow": 0.0, "wet": 0.25}
    top = n + 0.8
    return tf.Chart(name, tube.surf, (0, tf.TAU), (0, top), {0: tf.ring_cols(cols), 1: tf.ring_cols(4)},
                    {0: [0, 1, n, n + 0.5, top], 1: [0, 1.0, n + 0.35]},
                    tf.const_motion(tf.ARM_L), paint,
                    weight=0.95, mirror=True, group="hand", share=share, eps=(0.35, 0.2))


F = lambda b, k: [b, b + 22 * k, b + 40 * k]  # noqa: E731
charts += [
    finger("finger2", 0.072, 0.0090, 0.0010, HD, HP, [0.046, 0.028, 0.019], F(20, 1.1), [0.0104, 0.0100, 0.0092, 0.0080]),
    finger("finger1", 0.072, 0.0268, 0.0008, HD - 0.02 * HW, HP, [0.043, 0.026, 0.018], F(16, 1.0), [0.0104, 0.0098, 0.0090, 0.0078], "finger2"),
    finger("finger3", 0.071, -0.0088, 0.0014, HD, HP, [0.043, 0.026, 0.018], F(24, 1.15), [0.0102, 0.0096, 0.0088, 0.0077], "finger2"),
    finger("finger4", 0.067, -0.0255, 0.0020, HD + 0.01 * HW, HP, [0.035, 0.021, 0.016], F(28, 1.2), [0.0093, 0.0086, 0.0079, 0.0069], "finger2"),
    finger("thumb", 0.014, 0.0170, 0.006, HD * 0.86 + HW * 0.50 + HP * 0.22, HP * 0.55 - HW * 0.75, [0.043, 0.030, 0.020], [0, 16, 32],
           [0.0150, 0.0124, 0.0112, 0.0092]),
]


# Shirt front, waistcoat and tie, in the opening of the jacket.

_T = np.linspace(0, 1, 2001)
_Z = tf.pchip(coat.k, coat.v[:, 6], _T)
T_OF_Z = lambda z: np.interp(z, _Z, _T)  # noqa: E731


def vest_line(X):
    return 1.300 + X * 2.35


def front_relief(P):
    x, z = P[:, 0], P[:, 2]
    X = np.abs(x)
    vest = ss(-0.0035, 0.0035, vest_line(X) - z)
    d = 0.0050 * vest + 0.0022 * vest * ss(0.013, 0.010, (vest_line(X) - z) * 0.39)
    d += vest * 0.0016 * np.sin(z * 95 + X * 40) * gauss(z, 1.02, 0.05)
    d += 0.0020 * ss(0.965, 0.962, z)                       # ribbed hem
    knot = tie_sd(x, z)
    d += (1 - vest) * (0.0110 * ss(0.0015, -0.0050, knot[0]) + 0.0075 * ss(0.0015, -0.0050, knot[1])
                       - 0.0020 * gauss(z, 1.4295, 0.0024) * ss(0.014, 0.012, X))
    return d


def tie_sd(x, z):
    X = np.abs(x)
    kn = tf.sd_poly(X, z, [(-0.01, 1.471), (0.0175, 1.469), (0.0115, 1.430), (-0.01, 1.429)])
    bl = tf.sd_poly(X, z, [(-0.01, 1.431), (0.0110, 1.429), (0.0230, 1.350), (0.0250, 1.28), (-0.01, 1.28)])
    return kn, bl


def front_surf(a, t):
    a, z = np.asarray(a, float), np.asarray(t, float)
    tt = T_OF_Z(z)
    v = tf.pchip(coat.k, coat.v, tt)
    ins = 0.012
    a = np.sign(a) * np.minimum(np.abs(a), (v[:, 0] - ins) * 0.985)
    q = np.abs(a) / (v[:, 0] - ins)
    f = v[:, 3] + (v[:, 1] - ins) * (1 - q ** v[:, 4]) ** (1 / v[:, 4])
    P = np.stack([a, f, z], 1)
    P[:, 1] += front_relief(P)
    return P


def paint_front(a, t, P, cav):
    x, z = P[:, 0], P[:, 2]
    X = np.abs(x)
    vest = ss(-0.0020, 0.0020, vest_line(X) - z)
    rgb = cloth(P, cav, 91, "shirt", "shirt_dark", 0.05)
    kn, bl = tie_sd(x, z)
    tie = ss(0.0009, -0.0009, np.minimum(kn, bl))
    rgb = fa.mix(rgb, cloth(P, cav, 92, "tie", "tie_dark", 0.22), tie)
    v = cloth(P, cav, 93, "vest", "vest_dark", 0.12)
    rib = (np.sin(x * 1500) * 0.5 + 0.5) * ss(0.968, 0.960, z)
    v = fa.mix(v, C["vest_dark"], 0.30 * rib + 0.55 * gauss((vest_line(X) - z) * 0.39, 0.0125, 0.0012))
    rgb = fa.mix(rgb, v, vest)
    return {"rgb": rgb, "rough": 0.80 - 0.15 * tie * (1 - vest), "snow": 0.05, "wet": 0.35,
            "ao": 1 - 0.30 * ss(0.030, 0.062, X) - 0.18 * ss(1.40, 1.45, z)}


xs = [0.010, 0.024, 0.050, 0.098]
charts.append(tf.Chart("front", front_surf, (-0.098, 0.098), (0.930, 1.470),
                       {0: sym(xs), 1: sym([0.022, 0.050, 0.098]), 2: sym([0.040, 0.074])},
                       {0: [0.930, 0.955, 1.08, 1.20, 1.305, 1.375, 1.429, 1.470], 1: [0.930, 1.10, 1.30, 1.42, 1.47], 2: [0.93, 1.47]},
                       tf.const_motion(tf.BODY, 0), paint_front, weight=0.62, facing=(0, 1, 0), eps=(0.004, 0.006)))
lips.append(tf.Lip(charts[-1], "t", 0.930, lambda P, N: np.array([0, -0.016, 0.0]) * np.ones((len(P), 1)), 0.008, lods=(0,)))
# The neckband: closes the opening between the shirt front and the neck.
lips.append(tf.Lip(charts[-1], "t", 1.470, lambda P, N: np.stack([-0.45 * P[:, 0], 0 * P[:, 1] - 0.045, 0 * P[:, 2] + 0.004], 1), -0.008,
                   lods=(0, 1, 2)))


# Shirt collar: a fold round the neck, long points at the front.

COL_A = [0, 0.18, 0.38, 0.62, 1.0]


def collar_surf(a, t):
    """a: 0 the front point to 1 the centre back; t: 0 inside the fold, 0.25 the fold, 1 the lower edge."""
    a, t = np.asarray(a, float), np.asarray(t, float)
    th = deg(13) + a * deg(167)
    top = tf.pchip(COL_A, np.array([[1.4680, 0.0740], [1.4790, 0.0740], [1.4950, 0.0745], [1.5160, 0.0750], [1.5440, 0.0730]]), a)
    low = tf.pchip(COL_A, np.array([[1.4080, 0.1140], [1.4320, 0.1010], [1.4620, 0.0880], [1.4860, 0.0830], [1.5110, 0.0810]]), a)
    # The points splay: the lower edge starts further round than the fold.
    thl = th + deg(17) * ss(0.30, 0.0, a)
    k = ss(0, 1, np.clip((t - 0.25) / 0.75, 0, 1)) * 0.5 + 0.5 * np.clip((t - 0.25) / 0.75, 0, 1)
    ang = th + (thl - th) * k
    r = top[:, 1] + (low[:, 1] - top[:, 1]) * k + 0.0035 * np.sin(np.pi * np.clip(t, 0, 1))
    z = top[:, 0] + (low[:, 0] - top[:, 0]) * k
    ins = np.clip((0.25 - t) / 0.25, 0, 1)
    r, z = r - 0.0060 * ins, z - 0.018 * ins
    return np.stack([r * np.sin(ang), -0.017 + r * np.cos(ang), z], 1)


def paint_collar(a, t, P, cav):
    rgb = cloth(P, cav, 95, "shirt", "shirt_dark", 0.05)
    st = gauss(t, 0.93, 0.012) + gauss(a, 0.035, 0.006) * (t > 0.3)
    return {"rgb": fa.mix(rgb, C["shirt_dark"], 0.45 * st + 0.5 * ss(0.2, 0.0, t)), "rough": 0.78, "snow": 0.05, "wet": 0.35}


charts.append(tf.Chart("collar", collar_surf, (0, 1), (0, 1), {0: [0, 0.10, 0.24, 0.42, 0.68, 1], 1: [0, 0.10, 0.24, 0.50, 1]},
                       {0: [0, 0.25, 0.6, 1], 1: [0, 0.25, 1]}, tf.const_motion(tf.BODY, 0), paint_collar, weight=0.62,
                       mirror=True, eps=(0.03, 0.06), facing=(0.5, 0.5, 0.5)))
lips.append(tf.Lip(charts[-1], "a", 0.0, lambda P, N: -0.008 * N, 0.03, rng=(0.25, 1), lods=(0,)))


# Trousers: one chart per leg, pelvis half included. Above the crotch the section is a half pelvis whose
# inner wall (a > AW) lies on x = 0 and is left out; below it closes into the leg.

AW = 0.70
LEG = np.array([  # z, cx, half width, front, back, centre f
    (TROUSER_HEM, 0.0980, 0.0700, 0.0770, 0.0760, 0.002), (0.13, 0.0980, 0.0705, 0.0720, 0.0760, 0.000),
    (0.26, 0.0975, 0.0730, 0.0710, 0.0790, 0.000), (0.40, 0.0970, 0.0775, 0.0730, 0.0790, 0.000),
    (0.49, 0.0965, 0.0805, 0.0760, 0.0750, 0.000), (0.60, 0.0955, 0.0880, 0.0810, 0.0830, 0.000),
    (0.70, 0.0945, 0.0930, 0.0860, 0.0950, 0.000), (0.785, 0.0935, 0.0935, 0.0920, 0.1080, 0.000),
    (1.00, 0.0920, 0.0880, 0.0960, 0.1080, 0.000)])
PEL = np.array([  # z, outer x, front f, back f
    (0.60, 0.166, 0.082, -0.094), (0.70, 0.176, 0.090, -0.108), (0.785, 0.182, 0.099, -0.120), (0.90, 0.1790, 0.102, -0.122),
    (1.00, 0.1650, 0.098, -0.108)])


def leg_relief(P, ph, z):
    d = 0.0160 * folds(P, 0.050, 0.110, 401, 0.35) * gauss(z, 0.470, 0.070)
    d += 0.0150 * folds(P, 0.042, 0.100, 411, -0.4) * gauss(z, 0.140, 0.060)
    d += 0.0090 * folds(P, 0.070, 0.120, 421, 0.8) * gauss(z, 0.700, 0.080)
    d += 0.0022 * gauss(ph, deg(8), deg(6)) * ss(0.76, 0.66, z) * ss(0.10, 0.22, z)       # front crease
    d += 0.0022 * gauss(ph, deg(182), deg(6)) * ss(0.74, 0.62, z) * ss(0.10, 0.22, z)     # back crease
    d -= 0.0014 * gauss(ph, deg(96), deg(2.2))                                             # side seam
    d -= 0.0012 * gauss(z, TROUSER_HEM + 0.034, 0.0022)                                   # hem stitch
    return d


def leg_surf(a, t):
    """a: 0 the front on the centre line, round the outside to AW at the back, then the inner side to 1.
    t: 0 the waist (z = 1.0) to 1 the hem."""
    a, z = np.asarray(a, float), 1.0 + (TROUSER_HEM - 1.0) * np.asarray(t, float)
    outer = a <= AW
    q = np.where(outer, a / AW, (a - AW) / (1 - AW))
    v = tf.pchip(LEG[:, 0], LEG[:, 1:], z)
    ph = np.where(outer, deg(-32) + q * deg(244), deg(212) + q * deg(116))
    c, s = np.cos(ph), np.sin(ph)
    e = 2.15
    T = np.stack([v[:, 0] + v[:, 1] * tf.sexp(s, e), v[:, 4] + np.where(c > 0, v[:, 2], v[:, 3]) * tf.sexp(c, e), z], 1)
    # Hem: a touch lower at the heel, lifted over the instep.
    T[:, 2] += ss(TROUSER_HEM + 0.05, TROUSER_HEM, z) * (0.006 * np.maximum(c, 0) - 0.016 * np.maximum(-c, 0))
    r = np.stack([s * v[:, 1], c * v[:, 2], 0 * z], 1)
    r /= np.linalg.norm(r, axis=1, keepdims=True)
    T += r * leg_relief(T, ph, z)[:, None]
    p = tf.pchip(PEL[:, 0], PEL[:, 1:], z)
    ps = q * math.pi
    cp = np.cos(ps)
    D = np.stack([np.where(outer, p[:, 0] * tf.sexp(np.sin(ps), 2.3), 0.0),
                  np.where(outer, np.where(cp > 0, p[:, 1], -p[:, 2]) * tf.sexp(cp, 2.3), p[:, 2] + (p[:, 1] - p[:, 2]) * q), z], 1)
    k = ss(CROTCH - 0.115, CROTCH, z)[:, None]
    P = T * (1 - k) + D * k
    P[:, 0] = np.where(z >= CROTCH - 1e-9, P[:, 0], np.maximum(P[:, 0], 0.0045 * ss(CROTCH, CROTCH - 0.03, z)))
    P[(z >= CROTCH - 1e-9) & ((a >= AW) | (a <= 0) | (a >= 1)), 0] = 0.0
    fly = gauss(P[:, 0], 0.016, 0.0016) * (P[:, 1] > 0) * ss(0.76, 0.79, z)
    P[:, 1] -= 0.0016 * fly
    return P


def leg_motion(a, t, P):
    x, z = np.abs(P[:, 0]), P[:, 2]
    z0 = CROTCH + 0.145 * np.clip(x / 0.17, 0, 1)
    u = np.clip((z0 - z) / (0.100 - 0.035 * np.clip(x / 0.10, 0, 1)), 0, 1)
    u = np.where(z >= CROTCH - 1e-9, np.minimum(u, np.clip(x / 0.03, 0, 1)), u)
    u = np.where(u < 1e-4, 0.0, u)
    return np.where(u > 0, tf.LEG_L, tf.BODY), u


def paint_leg(a, t, P, cav):
    rgb = cloth(P, cav, 101)
    inner = ss(0.05, 0.02, P[:, 0]) * ss(0.45, 0.75, P[:, 2])
    return {"rgb": (rgb * (1 - 0.10 * inner)[:, None]).astype(np.float32), "rough": 0.80, "lower": 1.0, "snow": 0.05, "wet": 0.4,
            "flat": ss(0.09, 0.05, P[:, 0]) * ss(0.655, 0.70, P[:, 2]),
            "ao": 1 - 0.35 * inner - 0.30 * ss(0.74, 0.79, P[:, 2])}


LT = lambda *zs: [(1.0 - z) / (1.0 - TROUSER_HEM) for z in zs]  # noqa: E731
lcols = [0, 0.085, 0.19, 0.35, 0.51, 0.62, AW, 0.80, 0.90, 1.0]


def leg_skip(a, t):
    z = 1.0 + (TROUSER_HEM - 1.0) * t
    return (a > AW and z > CROTCH) or (z > 0.90 and a > 0.20)


charts.append(tf.Chart("leg", leg_surf, (0, 1), (0, 1),
                       {0: lcols, 1: [0, 0.10, 0.22, 0.35, 0.51, AW, 0.85, 1.0], 2: [0, 0.18, 0.35, 0.52, AW, 1.0]},
                       {0: LT(1.0, 0.875, 0.800, CROTCH, 0.690, 0.630, 0.545, 0.49, 0.435, 0.27, 0.125, TROUSER_HEM),
                        1: LT(1.0, 0.875, CROTCH, 0.670, 0.545, 0.49, 0.435, 0.125, TROUSER_HEM), 2: LT(0.945, CROTCH, 0.545, 0.435, TROUSER_HEM)},
                       leg_motion, paint_leg, weight=0.46, mirror=True, skip=leg_skip, group="leg", eps=(0.025, 0.012)))
lips.append(tf.Lip(charts[-1], "t", 1.0, lambda P, N: -0.035 * N, -0.012, lods=(0, 1, 2)))


# Shoes: Derby shoes with a welted sole and a block heel.

TOE_OUT = deg(5)
SH = np.array([  # f, half width, top z, centre x offset
    (-0.0900, 0.0, 0.030, 0.0), (-0.0880, 0.0190, 0.052, 0.0), (-0.0760, 0.0300, 0.078, 0.0), (-0.0450, 0.0345, 0.100, 0.0),
    (0.0050, 0.0345, 0.106, 0.0), (0.0450, 0.0365, 0.090, 0.001), (0.0900, 0.0430, 0.068, 0.002), (0.1300, 0.0450, 0.055, 0.001),
    (0.1650, 0.0390, 0.049, -0.002), (0.1870, 0.0250, 0.040, -0.004), (0.1950, 0.0, 0.022, -0.005)])


def shoe_surf(a, t):
    """a: round the section from the sole's middle; t: 0 the heel to 1 the toe."""
    a, t = np.asarray(a, float), np.asarray(t, float)
    f = np.interp(t, np.linspace(0, 1, len(SH)), SH[:, 0])
    v = tf.pchip(SH[:, 0], SH[:, 1:], f)
    w, h = v[:, 0], v[:, 1]
    c, s = -np.cos(a), np.sin(a)                       # a = 0 is down
    # Upper: a rounded section over a flat sole.
    y = np.where(c < 0, 0.5 * (1 + tf.sexp(c, 7.0)) * 0.62, 0.31 + 0.69 * tf.sexp(c, 1.9))
    x = w * tf.sexp(s, 3.4) * (1 - 0.22 * ss(0.35, 1.0, y))
    z = y * h
    # Welt: the sole stands out below 11 mm, the heel block has a breast.
    welt = ss(0.0125, 0.0105, z) * ss(0.35, 0.8, np.abs(tf.sexp(s, 3.4)))
    x = x + np.sign(s) * 0.0030 * welt * (w > 0.004)
    arch = 0.0085 * ss(-0.036, -0.030, f) * ss(0.075, 0.035, f) * ss(0.012, 0.0, z)
    z = z + arch + (0.0150 * ss(0.150, 0.197, f) + 0.0060 * ss(-0.066, -0.090, f)) * ss(0.03, 0.0, z)
    lace = gauss(np.mod(f - 0.026, 0.0125) - 0.00625, 0, 0.0022) * (f > 0.026) * (f < 0.0765) * ss(0.013, 0.010, np.abs(x))
    flap = ss(0.0012, -0.0012, tf.sd_poly(f, np.abs(x), [(0.0, 0.0), (0.082, 0.0), (0.078, 0.020), (0.045, 0.05), (0.0, 0.05)]))
    top = ss(0.55, 0.85, y)
    z = z + top * (0.0030 * lace + 0.0016 * flap - 0.0010 * gauss(f, 0.122, 0.0016))
    x = x + v[:, 2] + 0.096 + (f - 0.0) * math.tan(TOE_OUT)
    return np.stack([x, f, z], 1)


def paint_shoe(a, t, P, cav):
    z, f = P[:, 2], P[:, 1]
    rgb = cloth(P, cav, 111, "shoe", "shoe_dark", 0.20)
    sole = ss(0.0135, 0.0120, z)
    rgb = fa.mix(rgb, C["sole"], sole)
    rgb = fa.mix(rgb, C["shoe_dark"], 0.35 * ss(0.15, 0.19, f) * (1 - sole) + 0.7 * gauss(z, 0.0145, 0.0012))
    return {"rgb": rgb, "rough": 0.42 + 0.35 * sole, "snow": 0.0, "wet": 0.4}


tk = lambda *fs: [float(np.interp(x, SH[:, 0], np.linspace(0, 1, len(SH)))) for x in fs]  # noqa: E731
charts.append(tf.Chart("shoe", shoe_surf, (0, tf.TAU), (0, 1),
                       {0: [deg(x) for x in (0, 48, 84, 128, 180, 232, 276, 312, 360)], 1: [deg(x) for x in (0, 70, 130, 230, 290, 360)],
                        2: [deg(x) for x in (0, 90, 180, 270, 360)]},
                       {0: tk(-0.09, -0.083, -0.045, 0.030, 0.090, 0.135, 0.180, 0.195), 1: tk(-0.09, -0.078, -0.040, 0.020, 0.090, 0.165, 0.195),
                        2: tk(-0.09, -0.070, 0.010, 0.165, 0.195)},
                       tf.const_motion(tf.LEG_L), paint_shoe, weight=0.62, mirror=True, group="shoe", eps=(0.12, 0.02)))

if __name__ == "__main__":
    tf.finish_person(PIECE, charts, lips, RIG, out, __file__)
