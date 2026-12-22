"""_crater: the family file of the crater landforms (P6, owner PQ16 2026-12-21, refs approved:
assets-source/refs/crater/ref-1.jpg the dry bowl, ref-2.jpg the floor pool, ref-3.jpg the bowl depth only).

One old impact crater in a meadow hex: a slightly off-round bowl about 20 m across at its rim crest,
sunk about 3.5 m below the meadow, a low grassy raised rim about 1 m high, steeper grassy inner slopes
broken by ledges and blocks of weathered pale granite, a flat grassy floor. The rim and the bowl stay
well inside the six edges, which are plain Meadow at level 0 with meadow's border points.

The pipeline is massif_granite's (`_massif.build`), driven as `_hills.py` drives it: `_massif` reads its
landform and geometry through module globals at call time, so `configure` points them at one hex and
at this file's bowl. The granite look is the approved massif and peak granite (owner A55: pale granite,
grey-green moss, yellow lichen): `_massif.granite_shader` through `_hills.granite_shader` (its moss band
moved to the bowl's depths) and `_hills.tri_noise`. Neither `_massif.py` nor `_hills.py` is edited.

`_massif` was written for ground that only rises. Where it reads the sign of the rise, the crater
passes it the rise's magnitude (`interior_points`, `vertex_normals`), so the bowl takes the slope's
point spacing and shading normals instead of the flat ring's; meadow's hollows stay on the meadow and
out of the bowl (`height`).

Geometry contract (a `base` piece): the cap border is `hexgeo.border_ring(BORDER_SUBDIV)` at z = 0,
identical in every LOD, normals +Z; the skirt goes to z = -LEVEL_STEP, and nothing else reaches below
ZMIN (the base gate reads the lowest vertex as the skirt bottom), so the rock is closed off above it.
Kind base (LOD0 <= 4000 tris), KTX2 class piece: a 1024 atlas, normal, ORM and masks at 512. Pack hero.

The pool variant (`crater_pool`, ref-2) is the same bowl with a basin on its floor whose bed takes
the scree slot (a unique granite-gravel bake, no runtime grass) below the waterline, POOL_Y; the
engine draws the water (water contract §3c)."""
import json
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import hexgeo

import _hills
import _massif as M

fbm, sstep, smax = M.fbm, M.sstep, M.smax

# Nothing but the skirt may reach below this (m): the base gate takes the LOD0's lowest vertex as
# its skirt bottom, which must be -LEVEL_STEP within 5 mm.
ZMIN = -3.93

# --- the forms (Blender XY, metres; the bowl's centre at (SX, SY)) -------------------------------
COMMON = dict(KIND="base", ATLAS=1024, NORMAL_SIZE=512, ORM_SIZE=512, MASK_SIZE=512, SAMPLES=32, MARGIN=6,
              APRON_R=17.0,
              # Bowl: rim crest radius R0, its off-round (an ellipse along the corner bearing PHASE,
              # stretched by OVAL, plus WOB of noise), rim height H over the meadow, floor depth D
              # under it (ref-1: about 4 m below the meadow; ZMIN leaves the floor at -3.4..-3.55),
              # floor radius RF as a share of the rim radius, the outer flank's width W.
              SX=0.3, SY=-0.2, R0=9.8, OVAL=0.05, PHASE=30.0, WOB=0.035, H=1.0, D=3.42, RF=0.42, W=2.1,
              RIM=(0.4, 1.6),
              # Granite ledges and blocks on the inner slopes (ref-1: about eight groups, the larger
              # ones high on the far wall, torn out of the rim): (bearing deg from the centre, share of
              # the rim radius, half length along the contour, half width across it, height over the
              # ground at its centre, yaw off the contour deg).
              LEDGES=((100.0, 0.80, 2.5, 1.05, 1.35, 8.0), (138.0, 0.74, 1.5, 0.85, 1.05, -12.0),
                      (48.0, 0.80, 2.3, 1.05, 1.30, -6.0), (18.0, 0.68, 1.15, 0.75, 0.85, 20.0),
                      (-18.0, 0.82, 1.9, 0.90, 1.00, 5.0), (-108.0, 0.74, 2.1, 0.95, 1.10, -10.0),
                      (-150.0, 0.84, 1.4, 0.80, 0.80, 15.0), (178.0, 0.70, 1.6, 0.85, 0.95, 0.0)),
              # Gravel aprons downhill from the larger ledges (ledge index, half angle deg, length m),
              # since the pipeline needs scree in every LOD and weathered granite sheds it.
              APRONS=((0, 34.0, 3.6), (2, 32.0, 3.4), (5, 30.0, 3.2)),
              FAN_T=0.22, SPACING=((0.6, 0.6, 0.6, 1.2), (0.95, 0.95, 0.95, 1.9), (2.8, 2.8, 2.8, None)),
              FAN_STEP=(0.7, 1.0, 2.8), ROCK_TRIS=(720, 330, 90), VOX=0.15, VX=(-12.5, 12.5, -3.9, 3.6),
              BURY=0.8, SLAB=(1.3, 0.5, 0.22, 9.0), DIL_CARVE=(0.40, 0.55), JOINT=((0.05, 0.11), 0.26),
              SMOOTH_ITER=6, GRAIN=0.42, MOSS=(-0.6, -3.0), CAGE=(0.2, 0.4, 0.6), SCREE_CAGE=(0.6, 1.2),
              ROCK2_CAGE=(0.6, 1.4), POOL=None)

FORMS = {
    "crater": dict(),
    # ref-2: a small still pool on the floor, about 8 m across at its waterline, its basin (centre
    # offset from the bowl's, radius to the waterline, depth under it) cut into the floor. The floor
    # sits 0.4 m higher than the dry bowl's so the basin stays above ZMIN.
    "crater_pool": dict(D=2.95, POOL=dict(X=-0.3, Y=0.5, R=4.0, DEPTH=0.33)),
}
F = {}  # the configured form


def rim_fade(x, y):
    """0 at the border and on the RIM band's outer edge, 1 inside it."""
    return sstep(F["RIM"][0], F["RIM"][1], _hills.hex_dist(x, y))


def polar(x, y):
    """(r, theta, rho): distance and bearing from the bowl's centre, and the distance over the rim
    radius along that bearing (rho = 1 on the rim crest)."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    dx, dy = x - F["SX"], y - F["SY"]
    r = np.hypot(dx, dy)
    th = np.arctan2(dy, dx)
    wob = fbm(np.cos(th) * 1.6, np.sin(th) * 1.6, 1.0, 3, 29) - 0.5
    rr = F["R0"] * (1.0 + F["OVAL"] * np.cos(2.0 * (th - math.radians(F["PHASE"]))) + 2.0 * F["WOB"] * wob)
    return r, th, r / rr


def pool_bowl(x, y):
    """The pool basin's depth under the floor (m, >= 0), or 0 without a pool: a smooth dish to DEPTH
    at its centre, 0 a metre past its waterline radius."""
    p = F["POOL"]
    if not p:
        return np.zeros(np.shape(np.asarray(x, float)))
    q = np.hypot(np.asarray(x, float) - F["SX"] - p["X"], np.asarray(y, float) - F["SY"] - p["Y"])
    return (p["DEPTH"] + 0.12) * (1.0 - sstep(0.0, p["R"] + 1.0, q) ** 1.3)


def crater_grass(x, y):
    """The bowl: the floor at -D (a slight dish), the inner slope rising as a smoothstep to the rim
    crest H at rho = 1, the outer flank easing back to the meadow over W m; the rim's height wanders
    with the bearing, and soft ripples run over the slopes. The raised rim fades out toward the hex
    border (`rim_fade`), so the six edges are Meadow."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    r, th, rho = polar(x, y)
    rf = F["RF"]
    h_rim = F["H"] * (1.0 + 0.5 * (fbm(np.cos(th) * 2.2, np.sin(th) * 2.2, 1.0, 3, 47) - 0.5))
    t = np.clip((rho - rf) / (1.0 - rf), 0.0, 1.0)
    inner = -F["D"] + (F["D"] + h_rim) * sstep(0.0, 1.0, t)
    floor_dish = -0.10 * (1.0 - np.clip(rho / rf, 0.0, 1.0) ** 2)
    outer = h_rim * (1.0 - sstep(1.0, 1.0 + F["W"] / F["R0"], rho))
    env = 4.0 * t * (1.0 - t)
    ripple = env * 0.55 * (fbm(x, y, 5.0, 3, 61) - 0.5) + (rho < rf) * 0.12 * (fbm(x, y, 4.0, 2, 67) - 0.5)
    h = np.where(rho < 1.0, inner + floor_dish * (rho < rf) + ripple, outer)
    h = np.where(h > 0.0, h * rim_fade(x, y), h)
    return h - pool_bowl(x, y)


def ledge_frames():
    """Each ledge's centre and its (tangent, radial-in) unit axes, Blender XY."""
    out = []
    for bearing, rho, a, b, h, yaw in F["LEDGES"]:
        th = math.radians(bearing)
        # The rim radius along this bearing, from `polar` at a point on it.
        _r, _t, rho1 = polar(F["SX"] + math.cos(th), F["SY"] + math.sin(th))
        rr = 1.0 / float(rho1)
        cx, cy = F["SX"] + rho * rr * math.cos(th), F["SY"] + rho * rr * math.sin(th)
        ty = th + math.pi / 2.0 + math.radians(yaw)
        out.append(((cx, cy), (math.cos(ty), math.sin(ty)), (-math.cos(th), -math.sin(th)), a, b, h))
    return out


def crater_mass(x, y):
    """The ledges' tops (absolute): each a block with a near-flat top at its centre's ground plus its
    height (following the slope a little), steep rounded sides, smooth-maxed over a mass 4 m under
    the grass, so the rock is only the ledges. Uphill the slope buries a block's back; downhill it
    stands as a face."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    g = M.slope_h(x, y)
    m = g - 4.0
    for k, ((cx, cy), (tx, ty), _n, a, b, h) in enumerate(ledge_frames()):
        # A long ledge is two blocks split by a joint (ref-1's paired slabs), the second a little
        # lower; each block a superellipse (square-shouldered), flat topped. Its shoulder falls
        # over SH m (a side slope of at most 1.5 hh / SH, about 4): `rock_volume` dilates the mass
        # in heightfield distance, which on a near-vertical side reaches metres up into horns.
        parts = [(0.0, a, h)] if a < 1.8 else [(-0.47 * a, 0.56 * a, h), (0.50 * a, 0.50 * a, 0.82 * h)]
        for j, (off, aa, hh) in enumerate(parts):
            bx, by = cx + off * tx, cy + off * ty
            gc = float(M.slope_h(np.array([bx]), np.array([by]))[0])
            u = (x - bx) * tx + (y - by) * ty
            v = -(x - bx) * ty + (y - by) * tx
            e = (np.abs(u / aa) ** 4 + np.abs(v / b) ** 4) ** 0.25
            ang = np.arctan2(v, u)
            e = e * (1.0 + 0.12 * (fbm(np.cos(ang) * 1.8 + k * 7.0 + j, np.sin(ang) * 1.8, 1.0, 3, 71 + k) - 0.5))
            d_in = (1.0 - e) * min(aa, b)  # metres inside the outline
            sh = 0.5
            top = gc + 0.25 * (g - gc) + hh * sstep(-0.1, sh, d_in) - 2.5 * np.maximum(-d_in - 0.1, 0.0)
            m = smax(m, top, 0.12)
    return m


def apexes():
    """Each gravel apron's apex: just downhill (toward the bowl's centre) of its ledge's toe, its axis
    pointing down the slope."""
    out = []
    frames = ledge_frames()
    for k, half, length in F["APRONS"]:
        (cx, cy), _t, (nx, ny), _a, b, _h = frames[k]
        ax, ay = cx + nx * (b + 0.2), cy + ny * (b + 0.2)
        out.append((math.atan2(ny, nx), ax, ay, math.radians(half), length))
    return out


def fan_lift(x, y):
    """The gravel lens on the slope below each apron's apex: FAN_T thick on its axis near the apex,
    thinning to 0 at the wedge's sides and toe (the massif's fan, pointed downhill into the bowl)."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    lift = np.zeros(np.shape(x))
    for a, ax, ay, half, length in M.FAN_APEX:
        dx, dy = x - ax, y - ay
        along = dx * math.cos(a) + dy * math.sin(a)
        off = np.abs(np.angle(np.exp(1j * (np.arctan2(dy, dx) - a))))
        side = 1.0 - sstep(0.45 * half, half, off)
        reach = sstep(-0.4, 0.4, along) * (1.0 - sstep(0.35 * length, length, along))
        grain = 0.8 + 0.4 * fbm(x, y, 1.5, 2, 97)
        lift = np.maximum(lift, F["FAN_T"] * side * reach * grain)
    return lift


def pool_bed(x, y):
    """Where the pool's bed lies: under the waterline plus a 0.25 m wet margin."""
    p = F["POOL"]
    if not p:
        return np.zeros(np.shape(np.asarray(x, float)), bool)
    return M.height(x, y) < pool_y() + 0.25


def pool_y():
    """The pool's waterline (m): the floor's height at the basin's rim radius."""
    p = F["POOL"]
    return float(crater_grass(np.array([F["SX"] + p["X"] + p["R"]]), np.array([F["SY"] + p["Y"]]))[0]) \
        if p else None


_ORIG = {"interior_points": M.interior_points, "vertex_normals": M.vertex_normals,
         "rock_volume": M.rock_volume, "rebury_rim": M.rebury_rim, "rise": M.rise}


def magnitude_rise(fn):
    """`fn` with `_massif.rise` read as its magnitude, so the bowl counts as relief, not flat ring."""
    def wrapped(*a):
        M.rise = lambda x, y: np.abs(_ORIG["rise"](x, y))
        try:
            return fn(*a)
        finally:
            M.rise = _ORIG["rise"]
    return wrapped


def height(x, y):
    """The cap's height: the rise plus meadow's hollows where the ground is near the meadow plane
    (either side of it), so the bowl and the rim carry none."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    r = _ORIG["rise"](x, y)
    fall = sstep(0.0, M._terrain.FALLOFF, M.outline_dist(x, y))
    return r - fall * M.meadow_depth(x, y) * (1.0 - sstep(0.0, 0.6, np.abs(r)))


def classify(x, y):
    """`_hills.classify` (the massif's gravel classes, at least one face per LOD), plus, on the pool
    variant, its bed under the waterline as scree: gravel, no runtime grass under the water."""
    cls = _hills.classify(x, y)
    return np.where(pool_bed(x, y), "scree", cls)


def rock_volume():
    """The massif's rock volume, closed off at ZMIN + 0.05 so no rock reaches the skirt's level."""
    D, origin = _ORIG["rock_volume"]()
    zs = M.VZ0 + M.VOX * np.arange(D.shape[2])
    return np.maximum(D, ((ZMIN + 0.05) - zs)[None, None, :].astype(np.float32)), origin


def rebury_rim(obj, keep=0.3, depth=0.4):
    """The massif's rim push, then every vertex held at or above ZMIN (a deep push would reach it)."""
    _ORIG["rebury_rim"](obj, keep, depth)
    me = obj.data
    for v in me.vertices:
        if v.co.z < ZMIN:
            v.co.z = ZMIN
    me.update()


def configure(piece):
    """Point `_massif`'s globals (and `_hills.F`, which its shader and grain wrappers read) at one
    hex and at `piece`'s bowl."""
    F.clear()
    F.update(COMMON)
    F.update(FORMS[piece])
    _hills.F.clear()
    _hills.F.update(MOSS=F["MOSS"], GRAIN=F["GRAIN"])
    M.PIECE = piece
    M.SCREE = "unique"
    for k in ("KIND", "ATLAS", "NORMAL_SIZE", "ORM_SIZE", "MASK_SIZE", "SAMPLES", "MARGIN", "APRON_R", "SX", "SY",
              "FAN_T", "SPACING", "FAN_STEP", "ROCK_TRIS", "VOX", "BURY", "SMOOTH_ITER"):
        setattr(M, k, F[k])
    M.CAGE, M.MAX_RAY, M.AO_DIST = F["CAGE"]
    M.SCREE_CAGE, M.ROCK2_CAGE = F["SCREE_CAGE"], F["ROCK2_CAGE"]
    M.VX0, M.VX1, M.VZ0, M.VZ1 = F["VX"]
    M.SLAB_S, M.SLAB_ALPHA, M.SLAB_LIFT, M.SLAB_TILT = F["SLAB"]
    M.DIL, M.CARVE = F["DIL_CARVE"]
    M.JOINT_W, M.JOINT_D = F["JOINT"]
    M.SEGS = [(hexgeo.corner((k - 1) % 6), hexgeo.corner(k)) for k in range(6)]
    M.RING = hexgeo.border_ring(hexgeo.BORDER_SUBDIV)
    M.SPAN = 2.0 * max(max(abs(x), abs(y)) for x, y in M.RING) + 0.2
    # Anchors along the six corner bearings 13 m out, on the meadow past the rim (`build` puts
    # anchor n at CENTRES[1 + n] pushed 6 m further out from the origin).
    M.CENTRES = [(0.0, 0.0)] + [(7.0 * math.cos(math.radians(30.0 + 60.0 * n)),
                                 7.0 * math.sin(math.radians(30.0 + 60.0 * n))) for n in range(6)]
    M.outline_dist = _hills.hex_dist
    M.flank = _hills.no_flank
    M.slope_h = M.grass_h = crater_grass
    M.mass = crater_mass
    M.fan_lift = fan_lift
    M.height = height
    M.classify = classify
    M.interior_points = magnitude_rise(_ORIG["interior_points"])
    M.vertex_normals = magnitude_rise(_ORIG["vertex_normals"])
    M.rock_volume = rock_volume
    M.rebury_rim = rebury_rim
    M.granite_shader = _hills.granite_shader
    M.tri_noise = _hills.tri_noise
    M.FANS = tuple((math.degrees(a), math.degrees(half), length) for a, _x, _y, half, length in apexes())
    M.FAN_APEX = apexes()
    M._VOLUME.clear()
    # Invariants the base gate and the walker depend on: the border at the meadow level, the bowl
    # above ZMIN, the rim and bowl clear of the border by RIM[1].
    ring = np.array(M.RING)
    assert np.abs(crater_grass(ring[:, 0], ring[:, 1])).max() < 1e-9, f"{piece}: the bowl reaches the border"
    g = np.linspace(-14.0, 14.0, 281)
    X, Y = np.meshgrid(g, g)
    inside = _hills.hex_dist(X, Y) > 0.0
    low = float(height(X[inside], Y[inside]).min())
    assert low > ZMIN + 0.4, f"{piece}: the bowl floor {low:.2f} m is within 0.4 m of ZMIN"
    near = inside & (_hills.hex_dist(X, Y) < F["RIM"][0])
    assert np.abs(crater_grass(X[near], Y[near])).max() < 1e-6, f"{piece}: relief within {F['RIM'][0]} m of the border"
    print(f"{piece}: bowl floor {low:.3f} m, pool waterline {pool_y()}")


def build(piece, out, generator):
    """`_massif.build` for `piece` into the stage dir `out`, then the export report's KTX2 budget class
    set to `piece` (the massif's build writes `hero`; a base is a piece-class family, as the hills)."""
    configure(piece)
    M.build(out, generator)
    rep_path = pathlib.Path(out) / "export-report.json"
    rep = json.loads(rep_path.read_text())
    rep["budgetClass"] = "piece"
    rep_path.write_text(json.dumps(rep, indent=2, sort_keys=True) + "\n")
    if F["POOL"]:
        bake_path = pathlib.Path(out) / "bake-report.json"
        b = json.loads(bake_path.read_text())
        b["poolWaterlineM"] = round(pool_y(), 4)
        b["pool"] = {k: v for k, v in F["POOL"].items()}
        bake_path.write_text(json.dumps(b, indent=2, sort_keys=True) + "\n")
