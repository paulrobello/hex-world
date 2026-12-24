"""_volcano: the family file of the volcano, the third 7-cell mega tile (P6, spec
docs/superpowers/specs/2026-12-23-volcano-design.md; refs approved: assets-source/refs/volcano, ref-1.jpg
the tile at rest, ref-2.jpg the crater rock and crust only).

A dark cone of basalt and ash about 28 m high and 54 m across its foot, concave, open at the top in a
crater 13 m across and 7 m deep, rust-red and ochre scoria round the lip, erosion gullies down the
flanks, and three lava channels 120 degrees apart that run from notches in the lip toward the centres
of alternate ring cells and end in lumpy black tongues. Meadow, flat, at all 18 outer edges. The volcano
is at rest: no lava, smoke or glow is baked.

The pipeline is massif_granite's (`_massif.build`), driven through its module globals as `_mountain.py`
drives it; no approved helper is edited. What differs, all replaced from here:
- The rock is one analytic heightfield (`mass`), not a slab-carved volume. Its high poly is a 0.12 m grid
  of it with grain displaced along the normals (`rock_high`).
- Every rock LOD is a constrained triangulation of that heightfield (`rock_mesh`): structured strips
  along the channels and rings in the crater, then points added greedily where the error is largest.
- UV0 is analytic (`disc_uv`): the rock unrolled on one area-preserving disc, with no seams, so LOD1
  samples LOD0's texels without a transfer. LOD2 has the same disc in its own block.
- Colour and roughness are point attributes computed here (`paint`); the shader adds grain.

The lava part (`volcano_lava_lod<n>`, the spec's contract with the eruption): one crater disc and three
ribbons that are the rock LOD's own strip triangles lifted LAVA_LIFT along the normals, so the lava
clears that LOD's rock by the same few centimetres everywhere. UV0 is (across, flow s). It is added at
export, after the bakes and the collider, so it is in neither. Its UVs are not atlas UVs: the slot
`volcano_lava` samples nothing.

Frame: Blender XY metres, the vent on the pivot. Kind hero, KTX2 class hero, pack hero."""
import json
import math
import pathlib
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import bake, budgets, geom, materials, scene

import _massif as M

fbm, sstep, smax, vnoise = M.fbm, M.sstep, M.smax, M.vnoise

PIECE = "volcano"

# --- the form ------------------------------------------------------------------------------------
LIP_H, LIP_R = 28.0, 6.5  # the lip crest (contract)
FLOOR_H, FLOOR_R = 21.0, 4.1  # the crater floor (contract height)
FOOT_R = 27.2  # where the cone's profile reaches the meadow plane
PROFILE = (0.76, 1.65)  # the profile's concave share and its power; the rest falls evenly
# Channels: bearings (deg) of ring cells 0, 2 and 4, half width of the bed, depth under the cone's face,
# the height of the notch it leaves the crater by.
CHANNELS = (0.0, -120.0, 120.0)
BED_W, BED_D, NOTCH_H = 1.05, 1.35, 26.3
# Tongues: black lava fills the channel from T_START, spreads to T_W half width by T_MID and ends in a
# rounded front at T_END; its top stands T_H over the grass.
T_START, T_MID, T_END, T_W, T_H = 18.5, 28.2, 33.6, 5.3, 1.25
# Grass: a low apron climbing the foot (height at R_IN, falling to 0 at R_OUT, power).
A_G, R_IN, R_OUT, P_G = 1.7, 21.0, 29.5, 1.6
# Ash aprons (the pipeline's scree): thin crescents of washed-out ash along the cone's foot between the
# tongues, (bearing deg, half angle deg seen from the vent, width m at the middle).
ASH = ((58.0, 25.0, 3.0), (184.0, 22.0, 2.6), (-63.0, 26.0, 3.2))

# --- the lava part ---------------------------------------------------------------------------------
LAVA_LIFT = 0.075  # over the LOD's rock, along the normal (contract: 5 to 10 cm)
DISC_R = 3.6  # the crater disc's rim, on the floor
LAVA_END = 32.4  # where a ribbon ends (s = 1), on the tongue
S_LIP = 0.2  # s at the lip notch (contract)
# Per LOD: row step (m along the bed), quads across a ribbon, the disc's rings (radius, points; the
# last ring's free arcs get that many points between each pair of ribbons).
STRIP = ((1.0, 4, ((1.25, 9), (2.5, 15), (DISC_R, 5))), (2.1, 2, ((1.9, 9), (DISC_R, 3))), (6.2, 1, ((DISC_R, 1),)))
# Rock rings per LOD: points round the crater floor's edge, the wall's middle and the lip crest.
RINGS = ((40, 44, 60), (24, 26, 36), (9, 0, 15))

FORM = dict(KIND="hero", ATLAS=2048, NORMAL_SIZE=2048, ORM_SIZE=512, MASK_SIZE=1024, SAMPLES=32, MARGIN=8,
            APRON_R=36.0, FAN_T=0.32, SPACING=((1.0, 1.4, 2.0, 2.8), (1.5, 2.1, 3.0, 4.2), (4.2, 5.6, 8.4, None)),
            FAN_STEP=(0.8, 1.2, 2.6), ROCK_TRIS=(8700, 3900, 620), BURY=3.0,
            CAGE=(0.5, 1.0, 1.4), SCREE_CAGE=(0.6, 1.2), ROCK2_CAGE=(1.6, 3.2))
GRID = 0.12  # the high poly's spacing (m)
SKIN = 1.3  # how far under the grass the rock mesh reaches (m)


def smin(a, b, k):
    return -smax(-a, -b, k)


def polar(x, y):
    x, y = np.asarray(x, float), np.asarray(y, float)
    return np.hypot(x, y), np.arctan2(y, x)


def ring_noise(th, freq, seed, octaves=3):
    """Periodic noise in [-1, 1] round the axis, about `freq` cells per radian."""
    return 2.0 * fbm(np.cos(th) * freq + 31.0, np.sin(th) * freq + 17.0, 1.0, octaves, seed) - 1.0


def worley(x, y, seed):
    """(F1, F2, cell hash) of a jittered unit lattice."""
    fx, fy = np.floor(x), np.floor(y)
    ix, iy = fx.astype(np.int64), fy.astype(np.int64)
    f1, f2 = np.full(np.shape(x), 9.0), np.full(np.shape(x), 9.0)
    cell = np.zeros(np.shape(x))
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            px = ix + i + 0.15 + 0.7 * M._hash(ix + i, iy + j, seed)
            py = iy + j + 0.15 + 0.7 * M._hash(ix + i, iy + j, seed + 7)
            d = np.hypot(x - px, y - py)
            near = d < f1
            f2 = np.where(near, f1, np.minimum(f2, d))
            cell = np.where(near, M._hash(ix + i, iy + j, seed + 13), cell)
            f1 = np.where(near, d, f1)
    return f1, f2, cell


# --- profiles of the radius ------------------------------------------------------------------------

def outer_h(r, lip_r=LIP_R, foot_r=FOOT_R, lip_h=LIP_H):
    """The cone's face, extended inward past the lip and under the grass past the foot."""
    t = (np.asarray(r, float) - lip_r) / (foot_r - lip_r)
    a, p = PROFILE
    tc = np.clip(t, 0.0, 1.0)
    h = lip_h * (a * (1.0 - tc) ** p + (1.0 - a) * (1.0 - tc))
    return h - lip_h * (a * p + 1.0 - a) * np.minimum(t, 0.0) - 0.7 * (foot_r - lip_r) * np.maximum(t - 1.0, 0.0)


def inner_h(r, lip_r=LIP_R, floor_r=FLOOR_R, lip_h=LIP_H):
    """The crater: the floor, a talus toe, a steep wall that goes on rising past the lip."""
    q = (np.asarray(r, float) - floor_r) / (lip_r - floor_r)
    w = 0.22 * sstep(-0.12, 0.5, q) + 0.78 * sstep(0.12, 1.12, q)
    return FLOOR_H + (lip_h + 0.5 - FLOOR_H) * w + 6.0 * np.maximum(q - 1.05, 0.0)


def grass(r):
    t = np.clip((R_OUT - r) / (R_OUT - R_IN), 0.0, 1.0)
    return A_G * t ** P_G


def bed_h(r):
    """A channel's bed on its centre line, the same for all three: the crater floor, up the wall to the
    notch, down the cone BED_D under its face, then over the tongue's top."""
    r = np.asarray(r, float)
    depth = BED_D * (1.0 - 0.5 * sstep(T_START - 3.0, T_START + 3.0, r))
    cone = smin(smin(outer_h(r) - depth, inner_h(r), 0.5), np.full(np.shape(r), NOTCH_H), 0.5)
    top = grass(r) + T_H * (1.0 - 0.35 * sstep(T_MID, T_END, r))
    return np.where(r < 14.0, cone, smax(cone, top, 1.0))


def wander(r, k):
    """The bed's sideways offset (m) at radius r: a gentle bend down the cone, none at the notch."""
    amp = sstep(8.0, 14.0, r)
    return amp * (0.75 * np.sin(0.36 * r + 2.1 * k + 0.4) + 0.35 * np.sin(0.83 * r + 1.3 * k))


def bed_w(r):
    """Half width of the bed."""
    return BED_W * (0.85 + 0.15 * sstep(6.0, 10.0, r) + 0.25 * sstep(12.0, 20.0, r))


def tongue_w(r):
    """Half width of the tongue before its lobes; past T_MID its front is an ellipse (`tongue_in`)."""
    w = bed_w(r)
    return w + (T_W - w) * sstep(T_START + 2.0, T_MID - 1.0, r)


def ribbon_w(r):
    """Half width of the lava ribbon: inside the bed, then spread over the tongue."""
    r = np.asarray(r, float)
    front = np.sqrt(np.clip(1.0 - (np.maximum(r - T_MID, 0.0) / (T_END - T_MID + 0.6)) ** 2, 0.0, 1.0))
    return np.where(r < T_START, 0.86 * bed_w(r), smin(0.86 * bed_w(r) + 9.0 * sstep(T_START, 40.0, r),
                                                       0.56 * tongue_w(r) * front, 0.3))


def channel_frame(x, y, k):
    """(r, sideways distance from the bed's centre line) of channel k: the arc length at radius r."""
    r, th = polar(x, y)
    return r, r * np.angle(np.exp(1j * (th - math.radians(CHANNELS[k])))) - wander(r, k)


def channel_point(r, lat, k):
    """The point at radius r, `lat` m along the arc from channel k's centre line."""
    a = math.radians(CHANNELS[k]) + (lat + wander(r, k)) / np.maximum(r, 1e-6)
    return r * np.cos(a), r * np.sin(a)


def tongue_in(r, lat, k):
    """Metres inside the tongue's lobed outline (negative outside)."""
    lobes = 1.0 + 0.42 * (fbm(r * 0.9 + 40.0 * k, lat * 0.9 + 9.0, 2.6, 2, 211) - 0.36)
    side = tongue_w(r) * lobes - np.abs(lat)
    e = np.hypot(lat / T_W, np.maximum(r - T_MID, 0.0) / (T_END - T_MID))
    front = (lobes - e) * T_W
    return np.where(r < T_MID, side, front)


def lumps(r, lat, k):
    """The black lava's billows (m): rounded pillows drawn out along the flow, with smaller ones on
    them; 0 mean over a tongue, about."""
    wx = 0.5 * (fbm(r + 60.0 * k, lat, 2.4, 2, 223) - 0.5)
    f1, _f2, c = worley(r / 1.75 + wx + 50.0 * k, lat / 1.15 + wx, 227)
    g1, _g2, _c = worley(r / 1.0 + 50.0 * k, lat / 0.55, 229)
    big = np.sqrt(np.clip(1.0 - (f1 / 0.80) ** 2, 0.0, 1.0)) * (0.55 + 0.9 * c)
    small = np.sqrt(np.clip(1.0 - (g1 / 0.85) ** 2, 0.0, 1.0))
    return 0.85 * (big - 0.60) + 0.22 * (small - 0.6)


def ropes(x, y):
    """The tongues' crust for the high poly only: (height m, crease 0..1). Ropy folds bowed down the flow
    and broken into slabs, with deep dark creases between the slabs (ref-1)."""
    h, crease = np.zeros(np.shape(x)), np.zeros(np.shape(x))
    for k in range(3):
        r, lat = channel_frame(x, y, k)
        near = (np.abs(lat) < 14.0) & (r > T_START - 2.0)
        wx = 1.1 * (fbm(r + 20.0 * k, lat, 1.9, 3, 241) - 0.5)
        wy = 1.1 * (fbm(r + 20.0 * k, lat, 1.9, 3, 243) - 0.5)
        f1, f2, c = worley((r + wx) / 2.3 + 50.0 * k, (lat + wy) / 1.05, 247)
        gap = 1.0 - sstep(0.02, 0.24, f2 - f1)
        g1, g2, _c = worley((r + wx) / 1.15 + 50.0 * k, (lat + wy) / 0.46, 251)
        small = 1.0 - sstep(0.0, 0.20, g2 - g1)
        # Folds along the flow up the throat, bowed across it over the front.
        turn = sstep(T_START + 3.0, T_MID, r) * (0.35 + 0.65 * c)
        phase = (lat + wy) * (1.0 - turn) + (r + 0.10 * lat ** 2 + wx + 0.5 * c) * turn
        fold = 1.0 - np.abs(np.sin(math.pi * phase / 0.58))
        height = 0.26 * (0.5 - fold ** 1.5) + 0.22 * (c - 0.5) - 0.34 * gap - 0.06 * small
        h = np.where(near, height, h)
        crease = np.where(near, np.clip(gap + 0.30 * small + 0.50 * fold ** 2, 0.0, 1.0), crease)
    return h, crease


# --- the rock's surface ------------------------------------------------------------------------------

# (cells per radian, depth m, radii it fades in over, seed)
GULLIES = ((3.4, 0.80, 7.5, 13.0, 103), (7.1, 0.60, 8.5, 15.0, 107), (14.0, 0.34, 10.0, 18.0, 109))


def rills(x, y):
    """Fine wash lines down the flank, for the high poly only (m, 0 mean about)."""
    r, th = polar(x, y)
    th = th + 0.10 * (fbm(x, y, 3.0, 3, 401) - 0.5)
    out = 0.0
    for freq, depth, seed in ((22.0, 0.15, 403), (43.0, 0.09, 409)):
        n = vnoise(np.cos(th) * freq + 5.0 + 0.12 * r, np.sin(th) * freq + 3.0 - 0.10 * r, seed)
        out = out - depth * (np.abs(2.0 * n - 1.0) < 0.5) * (1.0 - 2.0 * np.abs(2.0 * n - 1.0))
    return out * sstep(LIP_R - 0.5, 9.0, r)


def gullies(x, y):
    """The flank's erosion (m, >= 0): V gullies down the fall line, more of them lower down."""
    r, th = polar(x, y)
    th = th + 0.22 * (fbm(x, y, 8.0, 3, 101) - 0.5)
    out = 0.0
    for freq, depth, r0, r1, seed in GULLIES:
        n = vnoise(np.cos(th) * freq + 5.0 + 0.05 * r, np.sin(th) * freq + 3.0 - 0.04 * r, seed)
        v = np.clip((1.0 - np.abs(2.0 * n - 1.0) - 0.62) / 0.38, 0.0, 1.0)
        out = out + depth * v ** 1.6 * sstep(r0, r1, r)
    return out * (1.0 - 0.75 * sstep(FOOT_R - 6.0, FOOT_R, r))


def lip_shape(th):
    """(crest radius, crest height, floor radius, foot radius) round the axis."""
    return (LIP_R + 0.42 * ring_noise(th, 1.1, 61), LIP_H - 0.04 + 0.55 * ring_noise(th, 1.5, 67),
            FLOOR_R + 0.35 * ring_noise(th, 1.6, 71), FOOT_R + 1.5 * ring_noise(th, 2.0, 73))


def mass(x, y):
    """The rock's top (absolute height). Where it lies under the grass the rock is buried."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    r, th = polar(x, y)
    lip_r, lip_h, floor_r, foot_r = lip_shape(th)
    face = outer_h(r, lip_r, foot_r, lip_h)
    face = face - gullies(x, y) + 0.5 * (fbm(x, y, 5.0, 3, 79) - 0.5) * sstep(7.0, 10.0, r)
    # The wall's buttresses: ribs and clefts down it, strongest half way up.
    q = np.clip((r - floor_r) / (lip_r - floor_r), 0.0, 1.0)
    ribs = ring_noise(th, 4.5, 83, 2) * 0.34 + ring_noise(th, 11.0, 89, 1) * 0.14
    wall = inner_h(r + ribs * 4.0 * q * (1.0 - q), lip_r, floor_r, lip_h)
    m = smin(face, wall, 0.9)
    for k in range(3):
        _r, lat = channel_frame(x, y, k)
        near = np.abs(lat) < 14.0
        up = r < T_START + 4.0
        bed, w = bed_h(r), bed_w(r)
        # Levees: lumpy banks either side, dying out on the tongue and at the lip.
        bank = 0.62 * np.exp(-((np.abs(lat) - w - 0.95) / 0.55) ** 2) * (0.5 + fbm(x, y, 1.6, 2, 97))
        m = m + bank * near * sstep(8.0, 12.0, r) * (1.0 - sstep(T_START, T_START + 4.0, r))
        rough = 0.10 * (fbm(x, y, 0.9, 2, 113) - 0.5) * sstep(FLOOR_R, 7.0, r)
        side = 1.7 - 0.75 * np.exp(-((r - LIP_R) / 1.6) ** 2)
        trough = bed + rough + side * np.maximum(np.abs(lat) - w, 0.0) + 0.10 * (lat / w) ** 2
        cut = np.where(near & up & (r > 2.0), trough, 1e3)
        k_cut = 0.35 * sstep(FLOOR_R - 0.5, FLOOR_R + 0.6, r) + 1.1 * np.exp(-((r - LIP_R) / 1.4) ** 2)
        m = np.where(cut < m + 2.0, smin(m, cut, k_cut), m)
        d = tongue_in(r, lat, k)
        f = sstep(-0.12, 1.05, d) ** 0.55
        g = grass(r)
        body = bed + lumps(r, lat, k) * sstep(T_START, T_START + 3.0, r) - 0.12 * (lat / np.maximum(tongue_w(r), 1.0)) ** 2
        t = g + (body - g) * f - 3.0 * np.maximum(-d - 0.1, 0.0)
        m = np.where(near & (r > T_START), smax(m, t, 0.22), m)
    floor = 0.10 * (fbm(x, y, 1.8, 3, 117) - 0.5) * (1.0 - sstep(FLOOR_R - 0.8, FLOOR_R, r))
    return m + floor


def grass_h(x, y):
    """The meadow under the rock: a low apron up the foot, flat from R_OUT and all round the rim."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    r, th = polar(x, y)
    return grass(r) * (1.0 + 0.25 * ring_noise(th, 2.0, 127)) * sstep(1.0, 4.0, M.outline_dist(x, y))


def no_flank(x, y):
    return np.zeros(np.shape(np.asarray(x, float)))


_FOOT = []


def foot_r(th):
    """The rock's foot (its outermost radius over the grass) along a bearing, from a table."""
    if not _FOOT:
        a = np.linspace(-math.pi, math.pi, 1441)
        rr = np.arange(20.0, 36.0, 0.05)
        up = mass(rr[None, :] * np.cos(a)[:, None], rr[None, :] * np.sin(a)[:, None]) > grass(rr)[None, :] * 1.1
        _FOOT[:] = [a, rr[up.shape[1] - 1 - np.argmax(up[:, ::-1], axis=1)]]
    return np.interp(th, *_FOOT)


def fan_lift(x, y):
    """The ash's thickness over the grass (m): FAN_T at the rock's foot, thinning to 0 over a crescent
    whose width swells and breaks up with the bearing."""
    r, th = polar(x, y)
    d = r - foot_r(th) + 1.2 * (fbm(x, y, 2.2, 3, 137) - 0.5)
    out = np.zeros(np.shape(r))
    for ang, half, width in ASH:
        off = np.abs(np.angle(np.exp(1j * (th - math.radians(ang))))) / math.radians(half)
        w = width * np.clip(1.0 - off ** 2, 0.0, 1.0)
        out = np.maximum(out, M.FAN_T * (1.0 - sstep(0.35 * w, np.maximum(w, 1e-3), d)) * sstep(0.0, 0.5, w)
                         * sstep(-3.0, -1.5, d))
    return out


def fan_points(step):
    """Ground points along each crescent, so every LOD carries it."""
    pts = []
    for ang, half, width in ASH:
        n = max(3, round(2.0 * math.radians(half) * 27.0 / (2.0 * step)))
        for a in np.radians(np.linspace(ang - 0.9 * half, ang + 0.9 * half, n)):
            r0 = float(foot_r(math.remainder(a, 2.0 * math.pi)))
            for t in np.arange(-0.6, width + 0.4, step):
                pts.append(((r0 + t) * math.cos(a), (r0 + t) * math.sin(a)))
    return pts


def classify(x, y):
    """Ground slot per face centre: 'scree' on the ash aprons, else 'cap' (grass); at least one ash
    face in every LOD, as `_massif.build` needs."""
    lift = M.fan_lift(x, y)
    cls = np.where(lift > 0.03, "scree", "cap")
    if not (cls == "scree").any():
        for a, ax, ay, _h, _l in M.FAN_APEX:
            cls[int(np.argmin(np.hypot(x - ax - 1.6 * math.cos(a), y - ay - 1.6 * math.sin(a))))] = "scree"
    return cls


def ash_apexes():
    """Each apron's apex: a metre up the rock from its foot along the apron's bearing."""
    out = []
    for ang, half, length in ASH:
        a = math.radians(ang)
        r = np.arange(15.0, 32.0, 0.05)
        x, y = r * math.cos(a), r * math.sin(a)
        r0 = float(r[int(np.argmax(mass(x, y) < grass_h(x, y)))]) - 1.0
        out.append((a, r0 * math.cos(a), r0 * math.sin(a), math.radians(half), length))
    return out


# --- the flow coordinate -----------------------------------------------------------------------------
_RS = np.linspace(0.0, LAVA_END, 325)
_RUN = {}


def bed_len(r, k):
    """Distance over the rock along channel k's centre line from the vent's axis (m), lumps included."""
    if k not in _RUN:
        x, y = channel_point(np.maximum(_RS, 1e-6), 0.0, k)
        z = mass(x, y)
        _RUN[k] = np.concatenate([[0.0], np.cumsum(np.sqrt(np.diff(x) ** 2 + np.diff(y) ** 2 + np.diff(z) ** 2))])
    return np.interp(r, _RS, _RUN[k])


S_DISC = S_LIP * DISC_R / 11.5  # s at the disc's rim: the crater floor's share of the 11.5 m climb to the notch


def disc_s(r):
    return S_DISC * r / DISC_R


def strip_rows(step, k):
    """Radii of ribbon k's rows: even over the rock from the disc's rim to LAVA_END, one on the notch."""
    l0, l1, l2 = (float(bed_len(q, k)) for q in (DISC_R, LIP_R, LAVA_END))
    n1, n2 = max(1, round((l1 - l0) / step)), max(2, round((l2 - l1) / step))
    rows = np.interp(np.concatenate([np.linspace(l0, l1, n1 + 1), np.linspace(l1, l2, n2 + 1)[1:]]), _RUN[k], _RS)
    rows[0], rows[n1], rows[-1] = DISC_R, LIP_R, LAVA_END
    return rows


_FLOW = {}


def flow_s(r, k):
    """s on channel k: S_DISC at the disc's rim, S_LIP at the notch (LIP_R), 1 at LAVA_END, even in the
    distance between LOD0's rows, so a front moves evenly over the mesh it is drawn on. Every LOD reads
    the same function."""
    if k not in _FLOW:
        rows = strip_rows(STRIP[0][0], k)
        x, y = channel_point(rows, 0.0, k)
        run = np.concatenate([[0.0], np.cumsum(np.sqrt(np.diff(x) ** 2 + np.diff(y) ** 2 + np.diff(mass(x, y)) ** 2))])
        lip = run[int(np.argmin(np.abs(rows - LIP_R)))]
        _FLOW[k] = rows, np.interp(run, [0.0, lip, run[-1]], [S_DISC, S_LIP, 1.0])
    return np.interp(r, *_FLOW[k])


def strip(lod):
    """The lava's plan for a LOD: (points (n, 3) of x, y, r; quads and tris as index lists; per corner
    (u, s); the outline's points). The rock LOD carries these exact faces."""
    step, across, rings = STRIP[lod]
    pts, faces, uvs = [], [], []

    def add(x, y):
        pts.append((float(x), float(y)))
        return len(pts) - 1

    # Rows evenly along the bed from the disc's rim to LAVA_END, with one on the lip notch.
    first = []
    for k in range(3):
        rows = strip_rows(step, k)
        idx = []
        for r in rows:
            w = float(ribbon_w(r))
            idx.append([add(*channel_point(r, w * (2.0 * j / across - 1.0), k)) for j in range(across + 1)])
        first.append(idx[0])
        for i in range(len(rows) - 1):
            for j in range(across):
                a, b, c, d = idx[i][j], idx[i + 1][j], idx[i + 1][j + 1], idx[i][j + 1]
                ua, ub = j / across, (j + 1) / across
                sa, sb = float(flow_s(rows[i], k)), float(flow_s(rows[i + 1], k))
                if (i + j) % 2:
                    faces += [(a, b, c), (a, c, d)]
                    uvs += [((ua, sa), (ua, sb), (ub, sb)), ((ua, sa), (ub, sb), (ub, sa))]
                else:
                    faces += [(a, b, d), (b, c, d)]
                    uvs += [((ua, sa), (ua, sb), (ub, sa)), ((ua, sb), (ub, sb), (ub, sa))]
    # The disc: its rim holds the ribbons' first rows, then rings in to the centre.
    ang = lambda i: math.atan2(pts[i][1], pts[i][0])
    order = sorted(range(3), key=lambda k: ang(first[k][across // 2]))
    rim = []
    for q, k in enumerate(order):
        rim += first[k]
        a0, a1 = ang(first[k][-1]), ang(first[order[(q + 1) % 3]][0])
        a1 += 2.0 * math.pi if a1 < a0 else 0.0
        for j in range(1, rings[-1][1] + 1):
            a = a0 + (a1 - a0) * j / (rings[-1][1] + 1)
            rim.append(add(DISC_R * math.cos(a), DISC_R * math.sin(a)))
    loops = [rim]
    for rr, n in reversed(rings[:-1]):
        loops.append([add(rr * math.cos(2 * math.pi * j / n), rr * math.sin(2 * math.pi * j / n)) for j in range(n)])
    centre = add(0.0, 0.0)

    def disc_uv_at(i, cx, cy):
        """u near 0.5 all over the disc (a disc has no edge for the shader to cool): it turns by a few
        hundredths with the bearing from the nearest channel, so no face is degenerate in UV."""
        x, y = pts[i]
        th = math.atan2(cy, cx)
        c = min((math.radians(b) for b in CHANNELS), key=lambda b: abs(math.remainder(th - b, 2 * math.pi)))
        here = math.remainder((math.atan2(y, x) if (x or y) else th) - c, 2 * math.pi)
        return (0.5 + 0.05 * here / math.radians(60.0), float(disc_s(math.hypot(x, y))))

    def disc_tri(a, b, c):
        cx, cy = sum(pts[i][0] for i in (a, b, c)) / 3.0, sum(pts[i][1] for i in (a, b, c)) / 3.0
        faces.append((a, b, c))
        uvs.append(tuple(disc_uv_at(i, cx, cy) for i in (a, b, c)))

    for outer, inner in zip(loops, loops[1:]):
        # Merge the two angle-sorted rings.
        o = sorted(outer, key=lambda i: ang(i) % (2 * math.pi))
        n = sorted(inner, key=lambda i: ang(i) % (2 * math.pi))
        oa = [ang(i) % (2 * math.pi) for i in o]
        na = [ang(i) % (2 * math.pi) for i in n]
        i = 0
        j = int(np.argmin([abs(math.remainder(a - oa[0], 2 * math.pi)) for a in na]))
        j0, ni, nj = j, 0, 0
        while ni < len(o) or nj < len(n):
            ao = oa[(i + 1) % len(o)] + 2 * math.pi * ((i + 1) // len(o))
            an = na[(j + 1) % len(n)] + 2 * math.pi * ((j + 1) // len(n))
            if j0 > len(n) / 2:
                an -= 2 * math.pi
            if nj >= len(n) or (ni < len(o) and ao <= an):
                disc_tri(o[i % len(o)], o[(i + 1) % len(o)], n[j % len(n)])
                i, ni = i + 1, ni + 1
            else:
                disc_tri(o[i % len(o)], n[(j + 1) % len(n)], n[j % len(n)])
                j, nj = j + 1, nj + 1
    last = sorted(loops[-1], key=lambda i: ang(i) % (2 * math.pi))
    for i in range(len(last)):
        disc_tri(last[i], last[(i + 1) % len(last)], centre)
    # Every face up (counter-clockwise from above).
    P = np.array(pts)
    for f, tri in enumerate(faces):
        a, b, c = P[list(tri)]
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        assert abs(area) > 1e-5, (PIECE, lod, "degenerate strip face", tri)
        if area < 0:
            faces[f], uvs[f] = tri[::-1], uvs[f][::-1]
    return P, faces, uvs


# --- the rock meshes -----------------------------------------------------------------------------------
STRIPS = {}


def in_strip(x, y, grow=0.0):
    """Whether a point lies in the lava's plan, grown by `grow` m."""
    r, _th = polar(x, y)
    inside = r < DISC_R + grow
    for k in range(3):
        _r, lat = channel_frame(x, y, k)
        inside |= (r > DISC_R - 0.5) & (r < LAVA_END + grow) & (np.abs(lat) < ribbon_w(np.minimum(r, LAVA_END)) + grow)
    return inside


def tongue_ring(k, inset, step):
    """Points every `step` m along the line `inset` m inside tongue k's outline (outside when negative), from
    where it leaves the cone round its front and back."""
    a = np.linspace(-1.0, 1.0, 1601)
    r0 = 26.0
    # Rays from a point inside the tongue on its centre line, over all bearings but the uphill ones.
    th = math.pi * 0.80 * a
    t = np.arange(0.2, 14.0, 0.02)
    r = r0 + t[None, :] * np.cos(th)[:, None]
    lat = t[None, :] * np.sin(th)[:, None]
    inside = tongue_in(r, lat, k) > inset
    j = np.argmin(inside, axis=1)
    pts = np.column_stack(channel_point(r[np.arange(len(a)), j], lat[np.arange(len(a)), j], k))
    run = np.concatenate([[0.0], np.cumsum(np.hypot(*np.diff(pts, axis=0).T))])
    n = max(3, round(run[-1] / step))
    return [tuple(pts[int(np.searchsorted(run, run[-1] * i / n).clip(0, len(run) - 1))]) for i in range(n + 1)]


def rock_mesh(lod, tris):
    """The rock LOD as (verts, faces): a constrained Delaunay triangulation of `mass` over the plan where
    the rock stands clear of SKIN under the grass, holding the lava strip's faces and the crater's rings,
    with points added where the vertical error across the surface is largest until `tris` is reached."""
    from mathutils.bvhtree import BVHTree
    from mathutils.geometry import delaunay_2d_cdt
    P, sfaces, uvs = strip(lod)
    fixed = [tuple(p) for p in P]
    edges = sorted({tuple(sorted((f[i], f[(i + 1) % 3]))) for f in sfaces for i in range(3)})
    dmin = (0.38, 0.55, 1.2)[lod]
    pts = list(fixed)

    T = P[np.array(sfaces)]
    # Outward distance to each edge line of the strip's triangles: all negative inside one.
    en = np.stack([T[:, (1, 2, 0), 1] - T[:, :, 1], T[:, :, 0] - T[:, (1, 2, 0), 0]], axis=2)
    en /= np.linalg.norm(en, axis=2, keepdims=True)

    def try_add(x, y, d):
        if float(M.outline_dist(x, y)) < 1.5:
            return False
        # Nothing on the strip's own faces: a coarse strip's chords stray from its smooth plan (`in_strip`).
        if ((en * (np.array([x, y]) - T)).sum(axis=2).max(axis=1) < 0.12).any():
            return False
        if any((x - q[0]) ** 2 + (y - q[1]) ** 2 < d * d for q in pts):
            return False
        pts.append((float(x), float(y)))
        return True

    crest = {}
    for n, share in zip(RINGS[lod], (0.04, 0.55, None)):
        for j in range(n):
            th = 2.0 * math.pi * (j + 0.5) / n
            lr, _h, fr, _f = (float(v) for v in lip_shape(np.array(th)))
            if share is None:  # the crest: the highest point across the lip
                rr = np.linspace(lr - 1.0, lr + 1.0, 81)
                r = float(rr[int(np.argmax(mass(rr * math.cos(th), rr * math.sin(th))))])
            else:
                r = fr + share * (lr - fr)
            x, y = r * math.cos(th), r * math.sin(th)
            if not in_strip(np.array(x), np.array(y), 0.3 * dmin) and try_add(x, y, 0.75 * dmin) and share is None:
                crest[j] = len(pts) - 1
    # The crest's neighbours are joined, so no edge crosses the thin lip and dents it.
    n = RINGS[lod][2]
    edges += [(crest[j], crest[(j + 1) % n]) for j in crest if (j + 1) % n in crest]
    # Round each tongue: its shoulder and, outside it, a ring well under the grass, so its front stands on
    # its own vertices and the shell's open rim stays buried.
    for k in range(3):
        for x, y in tongue_ring(k, 0.75, (0.9, 1.5, 3.4)[lod]):
            if not in_strip(np.array(x), np.array(y), 0.25 * dmin):
                try_add(x, y, 0.7 * dmin)
        for x, y in tongue_ring(k, -0.75, (1.6, 2.4, 3.6)[lod]):
            try_add(x, y, 0.9 * dmin)
    # A sparse lattice over the whole plan, out to where the rock is SKIN under the grass.
    s = (3.4, 4.6, 8.5)[lod]
    g = np.arange(-38.0, 38.01, s)
    for j, y in enumerate(g):
        for x in g + (s / 2.0 if j % 2 else 0.0):
            d = float(mass(x, y) - M.grass_h(x, y))
            if d > -SKIN - 0.8 * s and math.hypot(x, y) > 8.0 and not in_strip(np.array(x), np.array(y), 0.5 * dmin):
                try_add(x, y, 0.6 * s)
    # Error samples over the exposed rock, a little under the grass, and over the grass round the foot, where
    # a long triangle can bridge two tongues' or gullies' edges and stand clear of the ground.
    h = (0.24, 0.3, 0.45)[lod]
    g = np.arange(-36.0, 36.0, h)
    X, Y = (a.ravel() for a in np.meshgrid(g, g))
    Z = mass(X, Y)
    gx, gy = grad_mass(X, Y)
    ground = M.height(X, Y)
    bare = (Z < ground - 0.15) & (np.hypot(X, Y) < 36.0) & (M.outline_dist(X, Y) > 1.5)
    keep = ((Z > M.grass_h(X, Y) - 0.45) | bare) & ~in_strip(X, Y, 0.45 * dmin)
    X, Y, Z, ground, bare = X[keep], Y[keep], Z[keep], ground[keep], bare[keep]
    cosn = 1.0 / np.sqrt(1.0 + gx[keep] ** 2 + gy[keep] ** 2)

    def triangulate():
        co = [Vector(p) for p in pts]
        v, _e, f, _ov, _oe, _of = delaunay_2d_cdt(co, edges, [], 0, 1e-6)
        assert len(v) == len(pts), (len(v), len(pts))
        xy = np.array([(p.x, p.y) for p in v])
        f = np.array([list(t[:3]) for t in f])
        a, b, c = xy[f[:, 0]], xy[f[:, 1]], xy[f[:, 2]]
        area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
        f[area < 0] = f[area < 0][:, ::-1]
        ground = M.height(xy[:, 0], xy[:, 1])
        z = np.maximum(mass(xy[:, 0], xy[:, 1]), ground - SKIN)
        dead = (z < ground - 0.3)[f].all(axis=1)
        return np.column_stack([xy, z]), f[~dead & (np.abs(area) > 1e-5)]

    while True:
        verts, faces = triangulate()
        room = tris - len(faces)
        bvh = BVHTree.FromPolygons(verts.tolist(), faces.tolist())
        up = Vector((0.0, 0.0, -1.0))
        err = np.zeros(len(X))
        for i in range(len(X)):
            hit = bvh.ray_cast(Vector((X[i], Y[i], 60.0)), up)[0]
            if hit is None:
                continue
            # Over bare grass only what shows counts, fourfold: a stray slab is worse than a flat facet.
            err[i] = 4.0 * max(hit.z - ground[i], 0.0) if bare[i] else abs(hit.z - Z[i]) * cosn[i]
        if room < 12:
            break
        order = np.argsort(-err)
        want, added = max(4, min(room // 2, int(0.22 * len(faces) / 2.0) + 4)), 0
        for i in order[:6000]:
            if err[i] < 0.02 or added >= want:
                break
            added += try_add(X[i], Y[i], 0.45 * dmin if bare[i] else dmin)
        if not added:
            break
    stray = err[bare] / 4.0
    print(f"{PIECE}: rock LOD{lod} {len(faces)} tris ({len(sfaces)} under the lava), error p99 "
          f"{np.percentile(err[~bare], 99):.3f} max {err[~bare].max():.3f} m; over bare grass "
          f"{(stray > 0.05).sum() * h * h:.1f} m2, max {stray.max():.2f} m")
    at = np.argmax(np.where(bare, err, -1.0))
    assert stray.max() < 0.25, f"{PIECE}: LOD{lod} rock {stray.max():.2f} m over bare grass at {X[at]:.1f}, {Y[at]:.1f}"
    STRIPS[lod] = (P, sfaces, uvs)
    return verts, faces


def grad_mass(x, y, e=0.05):
    return ((mass(x + e, y) - mass(x - e, y)) / (2 * e), (mass(x, y + e) - mass(x, y - e)) / (2 * e))


def rock_object(name, lod, tris, mat):
    verts, faces = rock_mesh(lod, tris)
    used = np.unique(faces)
    remap = -np.ones(len(verts), np.int64)
    remap[used] = np.arange(len(used))
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts[used].tolist(), [], remap[faces].tolist())
    me.validate()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    o = scene.link(bpy.data.objects.new(name, me))
    M.rebury_rim(o)
    return o


def rock_lod(src, name, tris, mat=None, loose=False):
    """`_massif.build`'s LOD0 (from the cut high poly) and LOD1 (from LOD0): both built from `mass`.
    LOD1 takes LOD0's UVs, which are a function of the position."""
    lod = 1 if name.endswith("lod1_rock") else 0
    o = rock_object(name, lod, tris, mat if mat is not None else src.data.materials[0])
    if lod == 1:
        o.data.uv_layers.new(name="UVMap")
        write_rock_uv(o.data, list(o.data.polygons), LOD0_PLACE)
    return o


def rock_coarse(name, tris, mat):
    return rock_object(name, 2, tris, mat)


# --- UV0: the rock unrolled on an area-preserving disc ----------------------------------------------
_RR = np.linspace(0.0, 40.0, 4001)
_HH = np.where(_RR < FOOT_R, smin(outer_h(_RR), inner_h(_RR), 0.9), 0.0)
_RHO = np.sqrt(2.0 * np.concatenate([[0.0], np.cumsum(
    0.5 * (_RR[1:] + _RR[:-1]) * np.hypot(np.diff(_RR), np.where(_RR[1:] < FOOT_R, np.diff(_HH), 0.0)))]))
UV_TURN = math.radians(90.0)  # channel 0's tongue points up the atlas, the other two down and out
LOD0_PLACE = (M.G, 0.0, 1.0 - M.G, 1.0)


def disc_uv(x, y):
    """Metres on the unrolled disc, turned so the three tongues sit narrowest across the atlas."""
    r, th = polar(x, y)
    rho = np.interp(r, _RR, _RHO)
    return rho * np.cos(th + UV_TURN), rho * np.sin(th + UV_TURN)


UV_BOX = []  # [x min, x max, y min, y max] of the exposed rock on the disc (m)
ASH_ROW = 0.2  # share of a block's height kept for the ash aprons, over the disc


def uv_scale(su, sv):
    """(UV per metre, x offset, y offset) of the disc in a block su x sv: as large as fits."""
    x0, x1, y0, y1 = UV_BOX
    pad = 10.0 / M.ATLAS
    k = min((su - 2 * pad) / (x1 - x0), (sv * (1.0 - ASH_ROW) - 2 * pad) / (y1 - y0))
    return k, pad + 0.5 * (su - 2 * pad - k * (x1 - x0)) - k * x0, pad - k * y0


def write_rock_uv(me, polys, place):
    u0, v0, su, sv = place[:4]
    k, ox, oy = uv_scale(su, sv)
    uvl = me.uv_layers["UVMap"].data
    for p in polys:
        for li in p.loop_indices:
            co = me.vertices[me.loops[li].vertex_index].co
            x, y = disc_uv(co.x, co.y)
            uvl[li].uv = (u0 + ox + k * float(x), v0 + oy + k * float(y))


def write_ash_uv(me, polys, place):
    """The aprons side by side in the row over the disc, each flat in its own axes, at the density that
    fits (never over the disc's own by more than a quarter); stacked where they have a block alone (LOD1)."""
    u0, v0, su, sv = place[:4]
    pad = 10.0 / M.ATLAS
    by_fan = {}
    for p in polys:
        th = math.atan2(p.center.y, p.center.x)
        f = min(range(3), key=lambda i: abs(math.remainder(th - M.FAN_APEX[i][0], 2 * math.pi)))
        by_fan.setdefault(f, []).append(p)
    local = {}
    for f, ps in by_fan.items():
        a = M.FAN_APEX[f][0]
        ca, sa = math.cos(a), math.sin(a)
        for p in ps:
            for li in p.loop_indices:
                co = me.vertices[me.loops[li].vertex_index].co
                local.setdefault(f, {})[li] = (-co.x * sa + co.y * ca, -(co.x * ca + co.y * sa))
    size = {f: (max(q[0] for q in d.values()) - min(q[0] for q in d.values()),
                max(q[1] for q in d.values()) - min(q[1] for q in d.values())) for f, d in local.items()}
    alone = not any(True for m in me.materials if m and m.name.endswith("_rock"))
    row, base = (sv, 0.0) if alone else (sv * ASH_ROW, sv * (1.0 - ASH_ROW))
    along, across = (max, sum) if alone else (sum, max)
    k = min((su - 4 * pad) / along(s[0] for s in size.values()), (row - 4 * pad) / across(s[1] for s in size.values()))
    if not alone:
        k = min(k, 1.25 * uv_scale(su, sv)[0])
    uvl = me.uv_layers["UVMap"].data
    at = pad
    for f in sorted(local):
        d = local[f]
        x0, y0 = min(q[0] for q in d.values()), min(q[1] for q in d.values())
        for li, (x, y) in d.items():
            uvl[li].uv = (u0 + (pad if alone else at) + k * (x - x0), v0 + base + (at if alone else pad) + k * (y - y0))
        at += k * size[f][1 if alone else 0] + pad


def unwrap_into(obj, u0, v0, su, sv, prestretch=1.0, seams_from=None):
    """`_massif.unwrap_into` for these surfaces: the rock on the disc, the ash aprons in the row over it."""
    me = obj.data
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    rock = [p for p in me.polygons if me.materials[p.material_index].name.endswith("_rock")]
    ash = [p for p in me.polygons if not me.materials[p.material_index].name.endswith("_rock")]
    if rock:
        write_rock_uv(me, rock, (u0, v0, su, sv))
    if ash:
        write_ash_uv(me, ash, (u0, v0, su, sv))


# --- colour ---------------------------------------------------------------------------------------------

def lin(hex_):
    return np.array(materials.srgb(hex_)[:3])


ASH_DARK, ASH_LIGHT, ASH_BROWN = lin("#353233"), lin("#544f50"), lin("#51463f")
SCORIA_RED, SCORIA_DEEP, OCHRE = lin("#7c4429"), lin("#51301f"), lin("#8c6c36")
BED, LAVA_BLACK, LAVA_GREY = lin("#5a3a2f"), lin("#19181a"), lin("#39373b")
WALL, CRUST, CRACK = lin("#4a3e37"), lin("#3a3533"), lin("#161413")
GRASS = lin("#4f7d32")


def paint(co, nr):
    """(linear RGB, roughness) of the rock at points `co` with normals `nr`."""
    x, y, z = co.T
    r, th = polar(x, y)

    def mix(c, w, to):
        w = np.clip(w, 0.0, 1.0)[:, None]
        return c * (1.0 - w) + np.broadcast_to(to, c.shape) * w

    thw = th + 0.12 * (fbm(x, y, 5.0, 3, 301) - 0.5)
    streak = ring_noise(thw, 9.0, 303, 3)  # runs down the fall line
    broad = fbm(x, y, 9.0, 3, 307)
    c = mix(np.broadcast_to(ASH_DARK, (len(x), 3)).copy(), 0.5 + 1.1 * (broad - 0.5) + 0.28 * streak, ASH_LIGHT)
    c = mix(c, 0.55 * sstep(0.55, 0.75, fbm(x, y, 6.0, 3, 311)), ASH_BROWN)
    g = gullies(x, y)
    c = mix(c, 0.45 * sstep(0.25, 1.1, g), ASH_DARK * 0.8)
    # Scoria round the lip: patches of red and ochre that run down the face in ragged streaks.
    lip_r = lip_shape(th)[0]
    down = np.maximum(r - lip_r, 0.0)
    reach = 2.9 + 3.2 * ring_noise(thw, 2.6, 313, 2) + 2.6 * ring_noise(thw, 8.0, 317, 2)
    w = 1.0 - sstep(0.35 * reach, np.maximum(reach, 0.6) + 0.8, down)
    w = w * sstep(-1.5, -0.2, r - lip_r) * (0.8 + 0.35 * (fbm(x, y, 0.9, 2, 319) - 0.5))
    hue = ring_noise(th + 0.35 * (fbm(x, y, 2.5, 3, 323) - 0.5), 3.6, 327, 3) + 0.5 * (fbm(x, y, 1.3, 3, 329) - 0.5)
    scoria = mix(np.broadcast_to(SCORIA_RED, c.shape).copy(), sstep(-0.22, 0.12, hue), OCHRE)
    scoria = mix(scoria, sstep(-0.32, -0.6, hue), SCORIA_DEEP)
    w = w * (0.62 + 0.38 * sstep(-0.5, 0.3, ring_noise(thw, 17.0, 333, 2)))
    c = mix(c, 0.85 * w, scoria)
    # The crater: brown-grey wall, streaked; a cracked crust on the floor.
    inside = 1.0 - sstep(-0.9, -0.2, r - lip_r)
    wall = mix(np.broadcast_to(WALL, c.shape).copy(), 0.5 + 0.5 * ring_noise(th, 14.0, 331, 2), ASH_DARK * 0.85)
    wall = mix(wall, 0.5 * sstep(24.5, 27.5, z) * sstep(-0.2, 0.3, hue), SCORIA_RED)
    c = mix(c, inside, wall)
    f1, f2, cell = worley(x / 1.25 + 0.5 * fbm(x, y, 1.5, 2, 337), y / 1.25, 341)
    crust = mix(np.broadcast_to(CRUST, c.shape).copy(), 0.35 * cell, ASH_LIGHT)
    crust = mix(crust, 0.9 * (1.0 - sstep(0.02, 0.11, f2 - f1)), CRACK)
    c = mix(c, 1.0 - sstep(FLOOR_R - 0.5, FLOOR_R + 0.3, r), crust)
    rough = np.full(len(x), 0.93)
    crease = ropes(x, y)[1]
    for k in range(3):
        _r, lat = channel_frame(x, y, k)
        bw = bed_w(r)
        bed = (1.0 - sstep(bw, bw + 0.5, np.abs(lat))) * sstep(LIP_R - 1.2, LIP_R + 0.4, r)
        n = fbm(x, y, 0.8, 2, 347 + k)
        # Rust in patches and streaks over a dark bed, strongest under the notch, gone by the tongue.
        rust = sstep(0.36, 0.66, fbm(r * 0.45 + 30.0 * k, lat * 1.5, 1.0, 3, 353)) * (1.0 - 0.6 * sstep(9.0, 20.0, r))
        c = mix(c, 0.75 * bed, ASH_DARK * 0.8)
        c = mix(c, bed * rust, BED)
        bank = np.exp(-((np.abs(lat) - bw - 0.8) / 0.6) ** 2) * sstep(LIP_R, 9.0, r) * (1.0 - sstep(16.0, 22.0, r))
        c = mix(c, 0.35 * bank * sstep(0.35, 0.7, n), SCORIA_DEEP * 1.25)
        d = tongue_in(r, lat, k)
        black = sstep(-0.9, -0.35, d + 0.5 * (n - 0.5)) * sstep(T_START, T_START + 2.5, r + 2.0 * (n - 0.5))
        b = mix(np.broadcast_to(LAVA_GREY, c.shape).copy(), sstep(0.30, -0.25, lumps(r, lat, k)), LAVA_BLACK)
        b = mix(b, 0.85 * crease, LAVA_BLACK * 0.45)
        c = mix(c, black, b)
        rough = rough + (0.80 - rough) * black
    return np.clip(c, 0.004, 1.0).astype(np.float32), rough.astype(np.float32)


def set_paint(me, rgb, rough):
    a = me.attributes.new("paint", "FLOAT_COLOR", "POINT")
    a.data.foreach_set("color", np.column_stack([rgb, np.ones(len(rgb), np.float32)]).astype(np.float32).ravel())
    a = me.attributes.new("rough", "FLOAT", "POINT")
    a.data.foreach_set("value", np.asarray(rough, np.float32))


def ash_shader(name):
    """The painted colour and roughness with cinder grain: two noises, about 12 cm and 40 cm."""
    m = bpy.data.materials.new(name)
    nt = materials.ensure_nodes(m)
    N, L = nt.nodes, nt.links
    bsdf = next(n for n in N if n.type == "BSDF_PRINCIPLED")
    tc = N.new("ShaderNodeTexCoord")
    col = N.new("ShaderNodeAttribute")
    col.attribute_name = "paint"
    src = col.outputs["Color"]
    for scale, lo, hi in ((9.0, 0.80, 1.20), (2.6, 0.93, 1.07)):
        t = N.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value = scale
        t.inputs["Detail"].default_value = 2.0
        L.new(tc.outputs["Object"], t.inputs["Vector"])
        r = N.new("ShaderNodeMapRange")
        r.inputs["From Min"].default_value, r.inputs["From Max"].default_value = 0.3, 0.7
        r.inputs["To Min"].default_value, r.inputs["To Max"].default_value = lo, hi
        L.new(t.outputs["Fac"], r.inputs["Value"])
        v = N.new("ShaderNodeVectorMath")
        v.operation = "SCALE"
        L.new(src, v.inputs[0])
        L.new(r.outputs["Result"], v.inputs["Scale"])
        src = v.outputs[0]
    L.new(src, bsdf.inputs["Base Color"])
    ro = N.new("ShaderNodeAttribute")
    ro.attribute_name = "rough"
    L.new(ro.outputs["Fac"], bsdf.inputs["Roughness"])
    return m


def rock_high(mat):
    """The bake source: `mass` on a GRID lattice wherever the rock is above SKIN under the grass, its
    grain displaced along the normals, with the painted colour."""
    g = np.arange(-36.0, 36.0 + GRID / 2, GRID)
    X, Y = np.meshgrid(g, g)
    Z = mass(X, Y)
    n = len(g)
    ok = (Z > M.grass_h(X, Y) - SKIN)
    idx = np.arange(n * n).reshape(n, n)
    q = ok[:-1, :-1] & ok[:-1, 1:] & ok[1:, 1:] & ok[1:, :-1]
    quads = np.column_stack([idx[:-1, :-1][q], idx[:-1, 1:][q], idx[1:, 1:][q], idx[1:, :-1][q]])
    used = np.unique(quads)
    remap = -np.ones(n * n, np.int64)
    remap[used] = np.arange(len(used))
    co = np.column_stack([X.ravel()[used], Y.ravel()[used], Z.ravel()[used]])
    me = bpy.data.meshes.new(f"{PIECE}_rock_high")
    me.from_pydata(co.tolist(), [], remap[quads].tolist())
    me.update()
    co, nr = M._vertex_arrays(me)
    r, _th = polar(co[:, 0], co[:, 1])
    rock = 1.0 - 0.6 * (1.0 - sstep(FLOOR_R - 0.6, FLOOR_R, r))
    f1, f2, _c = worley(co[:, 0] / 1.25 + 0.5 * fbm(co[:, 0], co[:, 1], 1.5, 2, 337), co[:, 1] / 1.25, 341)
    crack = -0.10 * (1.0 - sstep(0.0, 0.14, f2 - f1)) * (1.0 - sstep(FLOOR_R - 0.6, FLOOR_R, r))
    disp = rock * (0.20 * (M.tri_noise(co, 1.3, 3) - 0.5) + 0.15 * (M.tri_noise(co, 0.45, 5) - 0.5)) + crack
    on_lava = np.max([sstep(-0.3, 0.3, tongue_in(r, channel_frame(co[:, 0], co[:, 1], k)[1], k))
                      * (np.abs(channel_frame(co[:, 0], co[:, 1], k)[1]) < 14.0) * (r > T_START) for k in range(3)], axis=0)
    disp = disp + rills(co[:, 0], co[:, 1]) * (1.0 - on_lava) + ropes(co[:, 0], co[:, 1])[0] * on_lava
    rgb, rough = paint(co, nr)
    co = co + nr * disp[:, None]
    me.vertices.foreach_set("co", co.ravel())
    for p in me.polygons:
        p.use_smooth = True
    set_paint(me, rgb, rough)
    me.materials.append(mat)
    me.update()
    print(f"{PIECE}: rock high poly {len(me.vertices)} verts, {len(me.polygons)} quads")
    return scene.link(bpy.data.objects.new(me.name, me))


_ORIG = {"ground_high_poly": M.ground_high_poly, "export_clean": M.export_clean}


def ground_high_poly(mat):
    """The massif's ground bake source, painted: the cone's ash on the aprons, grass elsewhere."""
    o = _ORIG["ground_high_poly"](mat)
    co, _nr = M._vertex_arrays(o.data)
    x, y = co[:, 0], co[:, 1]
    w = sstep(0.07, 0.20, M.fan_lift(x, y) + 0.08 * (fbm(x, y, 0.7, 3, 313) - 0.5))[:, None]
    ash = ASH_DARK * (1.0 - 0.6 * fbm(x, y, 3.0, 3, 307)[:, None]) + ASH_LIGHT * 0.6 * fbm(x, y, 3.0, 3, 307)[:, None]
    ash = ash + (ASH_BROWN - ash) * (0.6 * sstep(0.45, 0.7, fbm(x, y, 1.4, 2, 311)))[:, None]
    set_paint(o.data, (GRASS * (1.0 - w) + ash * w).astype(np.float32), np.full(len(x), 0.93))
    return o


# --- the lava part, masks and the measured contract -------------------------------------------------------
REPORT = {}


def lava_points(lod, body):
    """The strip's corners lifted off this LOD's rock, and the measures the gate repeats on the GLB: each
    corner moves by the mitre that puts all its lava faces LAVA_LIFT off the rock faces they cover (least
    squares where more than three meet), the shipped body still holds every covered face, and no lava
    sample lies under any rock."""
    P, faces, _uvs = STRIPS[lod]
    F = np.array(faces)
    V = np.column_stack([P, mass(P[:, 0], P[:, 1])])
    fn = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    fn /= np.linalg.norm(fn, axis=1, keepdims=True)
    out = V.copy()
    for i in range(len(V)):
        ns = fn[(F == i).any(axis=1)]
        out[i] += np.linalg.lstsq(ns, np.full(len(ns), LAVA_LIFT), rcond=0.08)[0]
    gap = np.einsum("fk,fck->fc", fn, out[F] - V[F])
    bvh = M.bvh_of(body)
    off = max((Vector(v) - bvh.find_nearest(Vector(v))[0]).length for v in np.concatenate([V, V[F].mean(axis=1)]))
    A, B, C = (out[F[:, i]] for i in range(3))
    S = np.concatenate([out, (A + B) / 2, (B + C) / 2, (C + A) / 2, (A + B + C) / 3])
    near, under = [], 0
    for q in S:
        near.append((Vector(q) - bvh.find_nearest(Vector(q))[0]).length)
        hit = bvh.ray_cast(Vector((q[0], q[1], 60.0)), Vector((0.0, 0.0, -1.0)))[0]
        under += hit is not None and hit.z > q[2]
    return out, {"tris": len(F), "clearanceM": [round(float(gap.min()), 4), round(float(gap.max()), 4)],
                 "nearestRockM": round(min(near), 4), "samplesUnderRock": int(under),
                 "coveredRockMovedM": round(off, 5), "reachM": round(float(np.hypot(out[:, 0], out[:, 1]).max()), 3),
                 "areaM2": round(float(np.linalg.norm(np.cross(B - A, C - A), axis=1).sum() / 2.0), 1)}


def lava_object(lod, body, mat):
    """`volcano_lava_lod<n>` (`lava_points`), with its flow UVs."""
    _P, faces, uvs = STRIPS[lod]
    out, rep = lava_points(lod, body)
    me = bpy.data.meshes.new(f"{PIECE}_lava_lod{lod}")
    me.from_pydata(out.tolist(), [], [list(f) for f in faces])
    me.update()
    layer = me.uv_layers.new(name="UVMap")
    # The exporter writes v as 1 - v, so the GLB's UV_0.y is s.
    for p, f, tri in zip(me.polygons, faces, uvs):
        assert list(p.vertices) == list(f)
        p.use_smooth = True
        for li, (u, s) in zip(p.loop_indices, tri):
            layer.data[li].uv = (u, 1.0 - s)
    me.materials.append(mat)
    o = scene.link(bpy.data.objects.new(me.name, me))
    o["kind"] = "lava"
    REPORT.setdefault("lava", {})[f"lod{lod}"] = rep
    print(f"{PIECE}: lava LOD{lod} {rep}")
    lo, hi = rep["clearanceM"]
    assert lo >= 0.05 and hi <= 0.10 and not rep["samplesUnderRock"] and rep["coveredRockMovedM"] < 0.002, (lod, rep)
    return o


def export_clean(root, lods, path):
    """`_massif.export_clean` with the lava part beside each LOD: bakes and collider are done by now."""
    mat = materials.pbr_material(f"{PIECE}_lava", materials.srgb("#2b2726"), 0.95)
    lava = [lava_object(i, body, mat) for i, body in enumerate(lods)]
    for o in lava:
        o.parent = root
    tris = [geom.tri_count(b) + geom.tri_count(o) for b, o in zip(lods, lava)]
    print(f"{PIECE}: tris per LOD with the lava {tris} ratios {tris[1] / tris[0]:.3f} {tris[2] / tris[0]:.3f}; "
          f"{REPORT['lava']}")
    budgets.check(tris, "hero", PIECE)
    REPORT["lodTris"] = tris
    # A prop anchor stands on open ground: move the three that fall on a tongue round the ring cell.
    for o in root.children:
        if o.name.startswith("anchor-prop-"):
            x, y = o.location.x, o.location.y
            if float(mass(x, y)) > float(M.height(x, y)):
                a, r = math.atan2(y, x) + math.radians(16.0), math.hypot(x, y)
                x, y = r * math.cos(a), r * math.sin(a)
                assert float(mass(x, y)) < float(M.height(x, y)) and float(M.outline_dist(x, y)) > 2.0, o.name
                o.location = (x, y, float(M.height(x, y)))
    body = lods[0].data
    co = np.array([v.co[:] for v in body.vertices])
    r = np.hypot(co[:, 0], co[:, 1])
    th = np.linspace(0.0, 2.0 * math.pi, 360, endpoint=False)
    rr = np.linspace(LIP_R - 1.5, LIP_R + 1.5, 121)
    z = mass(rr[None, :] * np.cos(th)[:, None], rr[None, :] * np.sin(th)[:, None])
    off = np.min([np.abs(np.angle(np.exp(1j * (th - math.radians(b))))) for b in CHANNELS], axis=0) > 0.45
    crest_r, crest_h = rr[z.argmax(axis=1)], z.max(axis=1)
    REPORT["contract"] = {
        "lipHeightM": round(float(crest_h[off].mean()), 3), "lipRadiusM": round(float(crest_r[off].mean()), 3),
        "lipHeightRangeM": [round(float(crest_h[off].min()), 3), round(float(crest_h[off].max()), 3)],
        "craterFloorM": round(float(co[(r < DISC_R + 0.05), 2].mean()), 3),
        "notchHeightM": round(float(bed_h(np.array(LIP_R))), 3), "channelBearingsRuntimeDeg": [-b for b in CHANNELS],
        "flowLengthM": [round(float(bed_len(LAVA_END, k)), 2) for k in range(3)], "topM": round(float(co[:, 2].max()), 3)}
    print(f"{PIECE}: contract {REPORT['contract']}")
    _ORIG["export_clean"](root, lods, path)


def dress_masks(out):
    """No snow and next to no porosity in the crater: masks R and G by the texel's place on the disc, in
    LOD0's block (shared by LOD1) and LOD2's."""
    path = str(pathlib.Path(out) / f"{PIECE}.masks.png")
    size, px = bake.load_png(path)
    cc = (np.arange(size) + 0.5) / size
    U, V = (a.ravel() for a in np.meshgrid(cc, cc))
    n = 0
    for u0, v0, su, sv in (LOD0_PLACE, (0.0, 2.0 * M.G, M.GS, M.GS)):
        k, ox, oy = uv_scale(su, sv)
        block = (U >= u0) & (U < u0 + su) & (V >= v0) & (V < v0 + sv * (1.0 - ASH_ROW))
        rho = np.hypot((U - u0 - ox) / k, (V - v0 - oy) / k)
        r = np.interp(rho, _RHO, _RR)
        w = np.where(block, 1.0 - sstep(FLOOR_R + 0.7, LIP_R - 0.3, r), 0.0)
        px[:, 0] *= 1.0 - w
        px[:, 1] += (0.02 - px[:, 1]) * w
        n += int((w > 0.5).sum())
    bake.write_png(size, px, path)
    return n


# --- wiring --------------------------------------------------------------------------------------------------

def configure():
    """Point `_massif`'s globals at the volcano (the footprint geometry stays the massif's)."""
    F = FORM
    M.PIECE = PIECE
    M.SCREE = "unique"
    for k in ("KIND", "ATLAS", "NORMAL_SIZE", "ORM_SIZE", "MASK_SIZE", "SAMPLES", "MARGIN", "APRON_R", "FAN_T",
              "SPACING", "FAN_STEP", "ROCK_TRIS", "BURY"):
        setattr(M, k, F[k])
    M.SX, M.SY, M.SUMMIT_H = 0.0, 0.0, LIP_H
    M.CAGE, M.MAX_RAY, M.AO_DIST = F["CAGE"]
    M.SCREE_CAGE, M.ROCK2_CAGE = F["SCREE_CAGE"], F["ROCK2_CAGE"]
    M.slope_h = M.grass_h = grass_h
    M.flank = no_flank
    M.mass = mass
    M.classify = classify
    M.fan_lift, M.fan_points = fan_lift, fan_points
    M.FANS = ASH
    M.FAN_APEX = ash_apexes()
    M.rock_high, M.rock_lod, M.rock_coarse = rock_high, rock_lod, rock_coarse
    M.unwrap_into = unwrap_into
    M.granite_shader = ash_shader
    M.ground_high_poly = ground_high_poly
    M.export_clean = export_clean
    M._VOLUME.clear()
    _FOOT.clear()
    _RUN.clear()
    _FLOW.clear()
    STRIPS.clear()
    REPORT.clear()
    # Invariants: the meadow flat at the rim and for 4 m inside its notches, the tongues inside 35 m.
    ring = np.array(M.RING)
    assert np.abs(M.rise(ring[:, 0], ring[:, 1])).max() < 1e-6, f"{PIECE}: the ground rises at the rim"
    g = np.linspace(-44.0, 44.0, 881)
    X, Y = np.meshgrid(g, g)
    d = M.outline_dist(X, Y)
    out = mass(X, Y) > M.height(X, Y)
    r = np.hypot(X, Y)
    assert M.rise(X[(d > 0.0) & (d < 1.0)], Y[(d > 0.0) & (d < 1.0)]).max() < 0.05, f"{PIECE}: relief at the rim"
    assert d[out].min() > 3.5, f"{PIECE}: rock {d[out].min():.2f} m from the rim"
    assert r[out].max() < 35.0, f"{PIECE}: rock reaches {r[out].max():.2f} m"
    ux, uy = disc_uv(X[mass(X, Y) > M.grass_h(X, Y) - SKIN - 0.4], Y[mass(X, Y) > M.grass_h(X, Y) - SKIN - 0.4])
    UV_BOX[:] = [float(ux.min()), float(ux.max()), float(uy.min()), float(uy.max())]
    REPORT["plan"] = {"rockFromRimM": round(float(d[out].min()), 2), "rockReachM": round(float(r[out].max()), 2),
                      "rockPlanM2": round(float(out.sum()) * (g[1] - g[0]) ** 2, 1)}
    print(f"{PIECE}: {REPORT['plan']}; UV box {[round(v, 1) for v in UV_BOX]} m, "
          f"{uv_scale(LOD0_PLACE[2], LOD0_PLACE[3])[0] * M.ATLAS:.1f} px/m")


def build(out, generator):
    """`_massif.build` for the volcano into the stage dir `out`, then the crater's masks and the reports'
    volcano entries (the lava's triangles count in `lodTris`)."""
    out = pathlib.Path(out)
    configure()
    M.build(out, generator)
    print(f"{PIECE}: crater masks on {dress_masks(out)} texels")
    rep = json.loads((out / "export-report.json").read_text())
    rep["lodTris"] = {f"{PIECE}_lod{i}": t for i, t in enumerate(REPORT["lodTris"])}
    rep["partTris"] = {f"{PIECE}_lava_lod{i}": REPORT["lava"][f"lod{i}"]["tris"] for i in range(3)}
    (out / "export-report.json").write_text(json.dumps(rep, indent=2, sort_keys=True) + "\n")
    b = json.loads((out / "bake-report.json").read_text())
    b["volcano"] = REPORT
    (out / "bake-report.json").write_text(json.dumps(b, indent=2, sort_keys=True) + "\n")
