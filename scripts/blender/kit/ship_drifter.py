"""ship_drifter: the steam drifter the player steers from its wheelhouse (P8; owner-approved ref
assets-source/refs/ships/ref-1.jpg, SHR1 O1, 2026-12-28; the bow name is left off). Scripted route.

Frame as `boat_sail`: z = 0 is the water at rest, the bow faces +x, the pivot is mid-hull. The hull is
16 m, its keel within the 1.6 m draft. Parts (`_boat.py`'s contract, a node per LOD): `wheel` turns about
its local X (fore and aft), `rudder` about its local Z (the stock), `propeller` about its local X.

Look: all timber and boarding is one slot, `planks`, on trim rows painted in numpy (`_ship.py`); painted
iron, hull paint and sail are colour slots with baked AO in the piece's masks."""
import json
import math
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import _boat as B
import _ship as S
import _ship_paint as paint
from lib import bake, budgets, export, geom, scene

P = "ship_drifter"
# colour (linear), roughness, masks hooks (R snow, G wetness)
SLOTS = {
    "planks": ((0.4, 0.25, 0.12), 0.7, (1.0, 0.3, 0.0)),
    "hull": ((0.02, 0.021, 0.024), 0.45, (1.0, 0.1, 0.0)),
    "red": ((0.25, 0.045, 0.036), 0.7, (1.0, 0.1, 0.0)),
    "white": ((0.68, 0.67, 0.62), 0.5, (1.0, 0.1, 0.0)),
    "buff": ((0.56, 0.4, 0.19), 0.45, (1.0, 0.1, 0.0)),
    "iron": ((0.03, 0.03, 0.033), 0.5, (1.0, 0.1, 0.0)),
    "sail": ((0.36, 0.1, 0.055), 0.85, (1.0, 0.5, 0.0)),
    "lamp_glass": ((0.36, 0.30, 0.20), 0.2, (0.0, 0.05, 1.0)),  # as town_lamp: a night emitter, on masks B
}
H = {"L2": 8.0, "HB": 2.3, "XM": -0.6, "TUCK": 0.06, "PB": 2.3, "F": 1.36, "SB": 0.8, "SS": 0.38, "XS": -1.5,
     "BW": 0.6, "T": 1.3, "XC": -3.2, "ZC": 0.42, "XF": 5.0, "KB": 0.85, "N": 2.9, "XFL": 1.5, "FLARE": 0.5}
STRAKE, LINE, BOOT = 0.45, 0.07, 0.12  # varnished strake, white line, top of the red
CAP_OUT, CAP_IN, WALL_T, COVER = 0.04, 0.14, 0.09, 0.22
KEEL_Z = -1.52
# Wheelhouse (outside), its floor and its eye.
HX0, HX1, HY = -1.75, 0.3, 1.0
CASE_Z, FLOOR_Z = 1.28, 1.30
SILL, HEAD, EAVE = FLOOR_Z + 1.04, FLOOR_Z + 1.90, FLOOR_Z + 1.97
TW = 0.06  # wall thickness
POST = 0.085
EYE = Vector((-0.85, 0.0, FLOOR_Z + 1.65))
WHEEL = Vector((-0.2, 0.0, FLOOR_Z + 0.80))
CASE_X0, CASE_Y = -5.0, 1.0
# The wheelhouse lamp hangs from the ceiling behind the helmsman's port shoulder; LAMP is its glass's centre.
LAMP, LAMP_R, LAMP_H = Vector((-1.38, 0.50, FLOOR_Z + 1.93)), 0.05, 0.10
MAST_X, MAST_TOP, HOUNDS = 3.75, 9.0, 7.2
MIZ_X, MIZ_TOP = -5.75, 7.3
FUN_X, FUN_R, FUN_TOP = -2.75, 0.37, 6.0
HATCH = (1.15, 2.95, 0.72)
CAPSTAN = Vector((5.05, 0.0, 0.0))
STOCK_X, PROP = -6.95, Vector((-6.5, 0.0, -0.93))
XS0 = [-8.0, -7.94, -7.75, -7.35, -6.7, -5.8, -4.6, -3.2, -1.6, 0.0, 1.5, 2.9, 4.1, 5.2, 6.1, 6.9, 7.55, 8.0]
XS1 = [-8.0, -7.85, -7.3, -6.3, -4.7, -2.6, 0.0, 2.4, 4.4, 6.0, 7.2, 8.0]
XS2 = [-8.0, -7.6, -6.2, -3.4, 0.0, 3.4, 5.8, 7.3, 8.0]
LOD = [
    {"xs": XS0, "black": 2, "red": 3, "cap": 3, "house": True, "mast": 10, "spar": 6, "fun": 18, "wire": 3, "cap_n": 14,
     "rim": 24, "spokes": 8, "gear": True, "cowl": 10},
    {"xs": XS1, "black": 1, "red": 2, "cap": 2, "house": False, "mast": 6, "spar": 4, "fun": 12, "wire": 3, "cap_n": 8,
     "gear": True, "cowl": 5},
    {"xs": XS2, "black": 1, "red": 1, "cap": 1, "house": False, "mast": 4, "spar": 3, "fun": 7, "wire": 0, "cap_n": 4,
     "gear": False, "cowl": 0},
]


def deck_z(x, y=0.0):
    return S.zd(H, x) + 0.05 * (1 - (y / H["HB"]) ** 2)


def foot(x):
    """How far inboard of the rail the bulwark's foot stands: its planking, inside the flared bow."""
    return WALL_T + S.hb(H, x) - S.y_at(H, x, S.zd(H, x))


def strip(m, a, b, uva, uvb, slot, ex):
    """Quads between two lines of points, a side's shared vertices, coincident corners dropped."""
    va, vb = [m.v(p) for p in a], [m.v(p) for p in b]
    for i in range(len(a) - 1):
        q = [(va[i], uva[i]), (va[i + 1], uva[i + 1]), (vb[i + 1], uvb[i + 1]), (vb[i], uvb[i])]
        cell(m, q, slot, ex(i) if callable(ex) else ex)
    return va, vb


def cell(m, q, slot, ex):
    out = []
    for v, uv in q:
        if all((v.co - w.co).length > 1e-5 for w, _ in out):
            out.append((v, uv))
    if len(out) > 2 and any(abs(v.co.y) > 1e-4 for v, _ in out):  # not a sliver on the centreline
        m.tface([v for v, _ in out], [uv for _, uv in out], ex, slot)


def hull(m, lod):
    xs, zero = S.fold_stations(H, lod["xs"])
    for sd in (1, -1):
        rail = [(x, S.hb(H, x), 0.0) for x in xs]
        run = S.runs(rail, zero)
        # Outer skin: the varnished strake, the white line, black, red.
        nb, nr = lod["black"], lod["red"]
        grid = []
        for x in xs:
            top, bot = S.zs(H, x), S.zk(H, x)
            z0 = top - STRAKE - LINE
            row = [top, top - STRAKE, z0]
            row += [z0 + (BOOT - z0) * k / nb for k in range(1, nb + 1)]
            row += [BOOT + (min(bot, BOOT) - BOOT) * k / nr for k in range(1, nr + 1)]
            row = [max(z, bot) for z in row]
            # The counter: below the white line the stern's stations lean forward.
            lean = 0.6 * min(max((-4.6 - x) / 3.4, 0.0), 1.0) ** 2
            grid.append([m.v((x + lean * max(z0 - z, 0.0), sd * S.y_at(H, x, z), z)) for z in row])
        slots = [S.UNIQUE, "white"] + ["hull"] * nb + ["red"] * nr
        for i in range(len(xs) - 1):
            nx, ny = S.normal(H, (xs[i] + xs[i + 1]) / 2)
            for j, slot in enumerate(slots):
                ex = Vector((nx, sd * ny, -0.05 * max(j - 1, 0) ** 1.5))
                uv = [S.uvr("timber", run[i], STRAKE), S.uvr("timber", run[i], 0), S.uvr("timber", run[i + 1], 0),
                      S.uvr("timber", run[i + 1], STRAKE)] if j == 0 else [(0, 0)] * 4
                cell(m, list(zip([grid[i][j], grid[i][j + 1], grid[i + 1][j + 1], grid[i + 1][j]], uv)), slot, ex)

        def line(d, z):
            return [(*(lambda p: (p[0], sd * p[1]))(S.offset(H, x, d(x) if callable(d) else d)), z(x)) for x in xs]

        def uv(name, t):
            return [S.uvr(name, s, t) for s in run]

        inn = lambda i: (-S.normal(H, (xs[i] + xs[i + 1]) / 2)[0], -sd * S.normal(H, (xs[i] + xs[i + 1]) / 2)[1], 0)
        out = lambda i: (S.normal(H, (xs[i] + xs[i + 1]) / 2)[0], sd * S.normal(H, (xs[i] + xs[i + 1]) / 2)[1], 0)
        up = (0, 0, 1)
        # Cap rail, bulwark, covering board and deck.
        full = lod["cap"] > 1  # the far LOD lays the cap flush on the strake
        rz = lambda x: S.zs(H, x) + (0.05 if full else 0.0)
        lo = lambda x: S.zs(H, x) - 0.012
        co, ci = line(-CAP_OUT if full else 0.0, rz), line(CAP_IN if full else WALL_T, rz)
        w = CAP_OUT + CAP_IN
        strip(m, co, ci, uv("varnish", 0.03), uv("varnish", 0.03 + w), S.UNIQUE, up)
        if lod["cap"] > 1:
            strip(m, line(0.0, lo), co, uv("varnish", 0.0), uv("varnish", 0.06), S.UNIQUE, out)
        if lod["cap"] > 2:
            strip(m, line(WALL_T, lo), ci, uv("varnish", 0.28), uv("varnish", 0.22), S.UNIQUE, inn)
        bul_top = rz if lod["cap"] < 3 else lo
        strip(m, line(foot, lambda x: S.zd(H, x)), line(WALL_T, bul_top), uv("bulwark", 0.0), uv("bulwark", H["BW"]), S.UNIQUE, inn)
        edge = line(foot, lambda x: S.zd(H, x))
        if lod["cap"] > 1:
            e2 = line(lambda x: foot(x) + COVER, lambda x: S.zd(H, x) + 0.004)
            strip(m, edge, e2, uv("cover", 0.0), uv("cover", COVER), S.UNIQUE, up)
            edge = e2
        mid = [(p[0], 0.0, deck_z(p[0])) for p in edge]
        duv = lambda pts: [S.uvr("deck", abs(p[0]) * 0.965, abs(p[1])) for p in pts]
        strip(m, edge, mid, duv(edge), duv(mid), S.UNIQUE, up)
    # Stem post, keel bar and the deadwood ahead of the propeller.
    top = S.zs(H, 8.0) + 0.17
    fx = max(x for x in xs if x <= H["XF"])
    m.box((-6.2, -0.05, KEEL_Z), (fx, 0.05, -H["T"] + 0.03), "red", skip=("+z",))
    if lod["gear"]:  # the heel under the propeller, to the rudder's foot
        m.box((-6.98, -0.05, KEEL_Z), (-6.2, 0.05, KEEL_Z + 0.06), "red", skip=("+x",))
    # The forefoot sweeps from the keel bar up into the stem along the hull's own line.
    fore = [x for x in xs if x > fx + 0.05]
    line = [(fx, KEEL_Z, -H["T"] + 0.12)] + [(x, S.zk(H, x) - 0.2, S.zk(H, x) + 0.13) for x in fore[:-1]]
    line.append((8.09, S.zk(H, 8.0), S.zk(H, 8.0) + 0.12))
    for (xa, la, ha), (xb, lb, hb) in zip(line, line[1:]):
        for sg in (1, -1):
            m.face([(xa, sg * 0.05, la), (xb, sg * 0.05, lb), (xb, sg * 0.05, hb), (xa, sg * 0.05, ha)], "red", (0, sg, 0))
        m.face([(xa, 0.05, la), (xb, 0.05, lb), (xb, -0.05, lb), (xa, -0.05, la)], "red", (0.3, 0, -1))
    zf = S.zk(H, 8.0)
    m.box((7.86, -0.065, zf), (8.09, 0.065, BOOT), "red", skip=("+z",))
    m.box((7.86, -0.065, BOOT), (8.09, 0.065, top), "hull", skip=("-z",) if lod["gear"] else ("-z", "-x"))
    if lod["house"]:
        rubbing(m, xs)
        stanchions(m)
    x0, x1 = -6.2, H["XC"]
    for sg in (1, -1):
        m.face([(x0, sg * 0.045, KEEL_Z + 0.02), (x1, sg * 0.045, KEEL_Z + 0.02), (x1, sg * 0.045, S.zk(H, x1) + 0.05),
                (-4.7, sg * 0.045, S.zk(H, -4.7) + 0.05), (x0, sg * 0.045, S.zk(H, x0) + 0.05)], "red", (0, sg, 0))
    m.face([(x0, 0.045, KEEL_Z + 0.02), (x0, -0.045, KEEL_Z + 0.02), (x0, -0.045, S.zk(H, x0) + 0.05), (x0, 0.045, S.zk(H, x0) + 0.05)],
           "red", (-1, 0, 0))


def stanchions(m):
    """The bulwark's timbers, from the deck to the cap rail, midway between the painted freeing ports."""
    for lo, hi in ((0.0, 7.3), (0.0, -7.7)):
        s, k, p = 0.0, 0, Vector((0.0, S.hb(H, 0.0)))
        for i in range(1, 801):
            x = lo + (hi - lo) * i / 800
            q = Vector((x, S.hb(H, x)))
            s += (q - p).length
            p = q
            if s < 0.45 + 0.9 * k:
                continue
            k += 1
            nx, ny = S.normal(H, x)
            for sd in (1, -1):
                n, t = Vector((-nx, -sd * ny, 0)), Vector((-sd * ny, nx, 0)) * 0.045
                c = Vector((*S.offset(H, x, foot(x) - 0.02), 0))
                c.y *= sd
                up = Vector((0, 0, H["BW"] - 0.01))
                c.z = S.zd(H, x)
                f = n * 0.09
                lean = Vector((*S.offset(H, x, WALL_T - 0.02), 0))
                up += Vector((lean.x - c.x, sd * lean.y - c.y, 0))
                m.quad(c - t + f, up, 2 * t, "bulwark", n, t0=0.165)
                m.quad(c - t, up, f, "bulwark", -t, t0=0.165)
                m.quad(c + t, up, f, "bulwark", t, t0=0.165)


def rubbing(m, xs):
    """The half-round rubbing strake along the black side, and the fairlead ring in the bow strake."""
    pts = [x for x in xs if -5.0 < x < 4.6]
    for sd in (1, -1):
        rows = []
        for i, x in enumerate(pts):
            z = S.zs(H, x) - STRAKE - LINE - 0.27
            out = 0.0 if i in (0, len(pts) - 1) else 0.08
            rows.append([(x, sd * (S.y_at(H, x, z + dz) + o), z + dz) for dz, o in ((0.05, -0.02), (0.0, out), (-0.05, -0.02))])
        for a, b in zip(rows, rows[1:]):
            for j in (0, 1):
                m.face([a[j], a[j + 1], b[j + 1], b[j]], "hull", (0, sd, 0.3 - 0.6 * j))
        x = 6.75
        z = S.zs(H, x) - 0.22
        nx, ny = S.normal(H, x)
        d = Vector((nx, sd * ny, -0.12)).normalized()
        c = Vector((x, sd * S.y_at(H, x, z), z)) - d * 0.03
        m.lathe(c, [(0.10, 0.0), (0.10, 0.05), (0.06, 0.055)], 10, "buff", axis=d)
        m.face(S.ring_pts(c + d * 0.045, d, 0.062, 10), "iron", d)


def wall(m, o, a, n, posts, inner):
    """One wall of the wheelhouse in its plane: `o` its foot, `a` the unit run, `n` the way it faces;
    `posts` [(u0, u1)] stand between the open windows; without posts it is a plain wall."""
    o, a = Vector(o), Vector(a)
    w = posts[-1][1] if posts else 2 * HY - (2 * TW if inner else 0)
    u0 = posts[0][0] if posts else 0.0
    z0 = o.z
    pan, trim = ("int", "ivar") if inner else ("ext", "varnish")
    up = Vector((0, 0, 1))

    def q(ua, ub, za, zb, name, s0=0.0, t0=0.0, swap=False):
        m.quad(o + a * ua + up * (za - z0), a * (ub - ua), up * (zb - za), name, n, s0, t0, swap)
    foot = z0 + 0.08
    q(u0, w, z0, foot, trim)
    if not posts:
        q(u0, w, foot, foot + 1.0, pan)
        q(u0, w, foot + 1.0, EAVE, pan)
        return
    q(u0, w, foot, SILL - 0.05, pan, t0=0.02)
    q(u0, w, SILL - 0.05, SILL, trim, t0=0.05)
    for k, (pa, pb) in enumerate(posts):
        q(pa, pb, SILL, HEAD, trim, 0.2 * k, 0.1, True)
    q(u0, w, HEAD, EAVE, trim, t0=0.12)


def wheelhouse(m):
    ln = HX1 - HX0
    f = [(0.0, POST)] + [((2 * HY - POST) * k / 3, (2 * HY - POST) * k / 3 + POST) for k in (1, 2)] + [(2 * HY - POST, 2 * HY)]
    sd = [(0.0, POST), (0.98, 0.98 + POST), (ln - 0.18, ln)]  # from the front corner aft
    oz = CASE_Z
    wall(m, (HX1, -HY, oz), (0, 1, 0), (1, 0, 0), f, False)
    fi = [(max(a, TW), min(b, 2 * HY - TW)) for a, b in f]
    wall(m, (HX1 - TW, -HY, FLOOR_Z), (0, 1, 0), (-1, 0, 0), fi, True)
    for s in (1, -1):
        wall(m, (HX1, s * HY, oz), (-1, 0, 0), (0, s, 0), sd, False)
        si = [(max(a, TW), min(b, ln - TW)) for a, b in sd]
        wall(m, (HX1, s * (HY - TW), FLOOR_Z), (-1, 0, 0), (0, -s, 0), si, True)
    wall(m, (HX0, -HY, oz), (0, 1, 0), (-1, 0, 0), [], False)
    wall(m, (HX0 + TW, -HY + TW, FLOOR_Z), (0, 1, 0), (1, 0, 0), [], True)
    # Reveals of the open windows.
    up = Vector((0, 0, HEAD - SILL))
    for (_, a), (b, _) in zip(f, f[1:]):
        o = Vector((HX1 - TW, -HY + a, SILL))
        m.quad(o, (0, b - a, 0), (TW, 0, 0), "varnish", (0, 0, 1))
        m.quad(o + up, (0, b - a, 0), (TW, 0, 0), "varnish", (0, 0, -1))
        m.quad(o, up, (TW, 0, 0), "varnish", (0, 1, 0))
        m.quad(o + Vector((0, b - a, 0)), up, (TW, 0, 0), "varnish", (0, -1, 0))
    for s in (1, -1):
        y0 = s * HY if s < 0 else HY - TW
        for (_, a), (b, _) in zip(sd, sd[1:]):
            o = Vector((HX1 - b, y0, SILL))
            m.quad(o, (b - a, 0, 0), (0, TW, 0), "varnish", (0, 0, 1))
            m.quad(o + up, (b - a, 0, 0), (0, TW, 0), "varnish", (0, 0, -1))
            m.quad(o, up, (0, TW, 0), "varnish", (1, 0, 0))
            m.quad(o + Vector((b - a, 0, 0)), up, (0, TW, 0), "varnish", (-1, 0, 0))
    xi0, xi1, yi = HX0 + TW, HX1 - TW, HY - TW
    # Floor, the door on the inside and outside of the aft wall.
    for s in (1, -1):
        m.quad((xi0, 0, FLOOR_Z), (xi1 - xi0, 0, 0), (0, s * yi, 0), "floor", (0, 0, 1))
    for x, n, nm in ((xi0 + 0.012, 1, "ivar"), (HX0 - 0.012, -1, "varnish")):
        for k, y in enumerate((-0.86, -0.51)):
            m.quad((x, y, FLOOR_Z + 0.03), (0, 0, 1.45), (0, 0.35, 0), nm, (n, 0, 0), t0=0.0)
        m.quad((x, -0.86, FLOOR_Z + 1.48), (0, 0.7, 0), (0, 0, 0.32), nm, (n, 0, 0))
    roof(m, True)
    # Wheel stand, binnacle and a shelf under the front windows.
    wz = WHEEL.z
    m.tbox((WHEEL.x + 0.07, -0.09, FLOOR_Z), (WHEEL.x + 0.21, 0.09, wz + 0.09), "ivar", skip=("-z",))
    m.quad((xi1 - 0.17, -yi, SILL - 0.05), (0, 2 * yi, 0), (0.17, 0, 0), "ivar", (0, 0, 1))
    m.quad((xi1 - 0.17, -yi, SILL - 0.10), (0, 2 * yi, 0), (0, 0, 0.05), "ivar", (-1, 0, 0))
    m.quad((xi1 - 0.17, -yi, SILL - 0.10), (0, 2 * yi, 0), (0.17, 0, 0), "ivar", (0, 0, -1))
    b = Vector((-0.17, -0.69, FLOOR_Z))
    m.lathe(b, [(0.12, 0.0), (0.09, 0.08), (0.09, 0.72), (0.14, 0.78), (0.14, 0.86), (0.12, 0.861)], 12, S.UNIQUE, "ivar")
    m.lathe(b + Vector((0, 0, 0.86)), [(0.125, 0.0), (0.125, 0.05), (0.105, 0.07), (0.10, 0.055)], 12, "buff")
    m.face(S.ring_pts(b + Vector((0, 0, 0.915)), (0, 0, 1), 0.10, 12), "iron", (0, 0, 1))
    m.box((b.x - 0.07, b.y - 0.006, b.z + 0.917), (b.x + 0.07, b.y + 0.006, b.z + 0.922), "white", skip=("-z",))


def lamp(m, full):
    """The ceiling lamp: a brass rose and gallery round a glass. Past LOD0 it hides in the closed wheelhouse and only
    its glass stays, so the slot is in every LOD that the runtime pairs."""
    foot = LAMP - Vector((0, 0, LAMP_H / 2))
    n = 8 if full else 3
    m.lathe(foot, [(LAMP_R * 0.7, 0.0), (LAMP_R, 0.03), (LAMP_R, LAMP_H)], n, "lamp_glass", caps=(True, False))
    if full:
        top = EAVE + 0.12 - 0.12 * (LAMP.y / (HY - TW)) ** 2 - foot.z
        m.lathe(foot, [(LAMP_R + 0.012, LAMP_H - 0.012), (LAMP_R + 0.012, LAMP_H + 0.012), (0.02, LAMP_H + 0.03), (0.02, top - 0.012), (0.05, top - 0.012),
                       (0.05, top + 0.01)], n, "buff", caps=(True, False))


def roof(m, inside):
    """The cambered roof with its overhang, in three strips each side of the ridge line."""
    xa, xb = HX0 - 0.1, HX1 + 0.13
    yo = HY + 0.1
    z = lambda y, d=0.0: EAVE + 0.20 - 0.17 * (y / yo) ** 2 + d
    ys = [0.0, 0.62, yo] if inside else [0.0, yo]
    for s in (1, -1):
        for y0, y1 in zip(ys, ys[1:]):
            p = [(xa, s * y0, z(y0)), (xb, s * y0, z(y0)), (xb, s * y1, z(y1)), (xa, s * y1, z(y1))]
            m.tface(p, [S.uvr("ext", q[0] - xa, 0.92 * abs(q[1])) for q in p], (0, 0, 1))
        # Fascia and the soffit back to the wall.
        zo = z(yo)
        m.quad((xa, s * yo, zo - 0.06), (xb - xa, 0, 0), (0, 0, 0.06), "varnish", (0, s, 0))
        if inside:
            m.quad((xa, s * yo, zo - 0.06), (xb - xa, 0, 0), (0, -s * (yo - HY + TW), 0), "varnish", (0, 0, -1))
            yi = HY - TW
            c = [0.0, yi]
            zi = lambda y: EAVE + 0.12 - 0.12 * (y / yi) ** 2
            for y0, y1 in zip(c, c[1:]):
                p = [(HX0 + TW, s * y0, zi(y0)), (HX1 - TW, s * y0, zi(y0)), (HX1 - TW, s * y1, zi(y1)), (HX0 + TW, s * y1, zi(y1))]
                m.tface(p, [S.uvr("ceil", q[0] - HX0 - TW, abs(q[1])) for q in p], (0, 0, -1))
    for x, n in ((xa, -1), (xb, 1)):
        for s in (1, -1):
            zo = z(yo) - 0.06
            pts = [(x, 0, zo), (x, s * yo, zo)] + [(x, s * y, z(y)) for y in reversed(ys)]
            m.tface(pts, [S.uvr("varnish", 1.0 + q[1], q[2] - zo) for q in pts], (n, 0, 0))
            if inside:
                # The gable between ceiling and the wall head, and the overhang's underside.
                xi = HX0 + TW if n < 0 else HX1 - TW
                g = [(xi, 0, EAVE), (xi, s * (HY - TW), EAVE), (xi, 0, EAVE + 0.12)]
                m.tface(g, [S.uvr("int", 1.0 + q[1], q[2] - EAVE) for q in g], (-n, 0, 0))
        if inside:
            xw = HX0 if n < 0 else HX1
            m.quad((min(x, xw), -HY, z(yo) - 0.06), (0, 2 * HY, 0), (abs(x - xw), 0, 0), "varnish", (0, 0, -1), t0=0.05)


def house_closed(m):
    """The wheelhouse from outside only, for LOD1 and LOD2: dark panes on its walls."""
    for o, a, n, w in (((HX1, -HY), (0, 1, 0), (1, 0, 0), 2 * HY), ((HX0, -HY), (0, 1, 0), (-1, 0, 0), 2 * HY),
                       ((HX0, HY), (1, 0, 0), (0, 1, 0), HX1 - HX0), ((HX0, -HY), (1, 0, 0), (0, -1, 0), HX1 - HX0)):
        pane = n[0] >= 0
        o, a = Vector((*o, CASE_Z)), Vector(a)
        zs = [CASE_Z, SILL if pane else CASE_Z + 1.0, EAVE + 0.05]
        m.quad(o, a * w, (0, 0, zs[1] - zs[0]), "ext", n)
        m.quad(o + Vector((0, 0, zs[1] - zs[0])), a * w, (0, 0, zs[2] - zs[1]), "ext", n)
        if pane:
            m.quad(o + a * 0.1 + Vector(n) * 0.03 + Vector((0, 0, SILL - CASE_Z)), a * min(w - 0.2, 1.45), (0, 0, 0.5), "dark", n)
    roof(m, False)


def body(i):
    lod = LOD[i]
    m = S.Mesh(P, SLOTS)
    hull(m, lod)
    sk = ("-z",)
    zc = deck_z(CASE_X0) - 0.1
    m.box((CASE_X0, -CASE_Y, zc), (HX1, CASE_Y, CASE_Z), "iron", skip=sk)
    if lod["house"]:
        wheelhouse(m)
        m.box((HX0 + 0.35, 1.02, EAVE + 0.06), (HX0 + 0.95, 1.05, EAVE + 0.27), "iron", skip=sk)
        m.box((HX0 + 0.35, -1.05, EAVE + 0.06), (HX0 + 0.95, -1.02, EAVE + 0.27), "iron", skip=sk)
        m.box((HX0 + 0.8, 1.05, EAVE + 0.09), (HX0 + 0.9, 1.13, EAVE + 0.22), "red", skip=())
        lamp(m, True)
    else:
        house_closed(m)
        if i == 1:
            lamp(m, False)
    # Funnel, its lip and dark throat, the steam pipe, the cowls and the engine skylight.
    fb = Vector((FUN_X, 0, CASE_Z))
    ht = FUN_TOP - CASE_Z
    n = lod["fun"]
    if i < 2:
        m.lathe(fb, [(FUN_R + 0.06, 0.0), (FUN_R + 0.06, 0.06), (FUN_R, 0.06), (FUN_R, ht * 0.74)], n, "buff")
        m.lathe(fb, [(FUN_R + 0.005, ht * 0.74), (FUN_R + 0.005, ht - 0.07), (FUN_R + 0.05, ht - 0.05), (FUN_R + 0.05, ht), (FUN_R - 0.03, ht)], n, "iron")
        m.lathe(fb, [(FUN_R - 0.03, ht - 0.5), (FUN_R - 0.03, ht)], n, "iron", inside=True, caps=(False, False))
        c = fb + Vector((0, 0, ht - 0.5))
        m.face([c + Vector((math.cos(2 * math.pi * (k + 0.5) / n), math.sin(2 * math.pi * (k + 0.5) / n), 0)) * (FUN_R - 0.03) for k in range(n)],
               "iron", (0, 0, 1))
        m.tube2([(FUN_X + 0.1, 0.44, CASE_Z), (FUN_X + 0.1, 0.44, FUN_TOP - 1.0)], (0.05, 0.05), lod["spar"], "buff", caps=(False, True))
        for y in (0.68, -0.68):
            cowl(m, Vector((-3.75, y, CASE_Z)), lod["cowl"])
        m.box((-4.75, -0.45, CASE_Z), (-4.05, 0.45, CASE_Z + 0.16), "iron", skip=sk)
    else:
        m.lathe(fb, [(FUN_R, 0.0), (FUN_R, ht * 0.74)], n, "buff")
        m.lathe(fb, [(FUN_R, ht * 0.74), (FUN_R, ht)], n, "iron", caps=(False, True))
    # Masts.
    k = lod["mast"]
    dz = deck_z(MAST_X) - 0.03
    m.tube2([(MAST_X, 0, dz), (MAST_X, 0, HOUNDS)], (0.125, 0.095), k, S.UNIQUE, "varnish", caps=(False, i < 2))
    m.tube2([(MAST_X, 0, HOUNDS), (MAST_X, 0, MAST_TOP)], (0.075, 0.05), k, S.UNIQUE, "varnish", caps=(False, i < 2))
    mz = deck_z(MIZ_X) - 0.03
    m.tube2([(MIZ_X, 0, mz), (MIZ_X, 0, MIZ_TOP)], (0.10, 0.05), k, S.UNIQUE, "varnish", caps=(False, i < 2))
    sail(m, lod, i)
    hatch(m, i)
    if lod["gear"]:
        gear(m, lod, i)
    if lod["wire"]:
        rig(m, lod, i)
    return m.obj(f"{P}_lod{i}")


def cowl(m, b, n):
    m.lathe(b, [(0.11, 0.0), (0.11, 0.85)], n, "buff")
    d = Vector((1, 0, 0.12)).normalized()
    c = b + Vector((-0.10, 0, 1.0))
    m.lathe(c, [(0.10, 0.0), (0.17, 0.08), (0.21, 0.27)], n, "buff", caps=(True, False), axis=d)
    m.lathe(c, [(0.12, 0.1), (0.21, 0.27)], n, "red", caps=(False, False), axis=d, inside=True)
    e = c + d * 0.1
    m.face([Vector(p) for p in S.ring_pts(e, d, 0.12, n)], "iron", d)


def sail(m, lod, i):
    """Boom, gaff and the tan mizzen, set as one still part of the body."""
    fz = 2.75
    boom = Vector((MIZ_X - 2.35, 0, fz + 0.2))
    throat = Vector((MIZ_X - 0.08, 0, 5.05))
    peak = throat + Vector((-1.45, 0, 1.35))
    n = lod["spar"]
    m.tube2([(MIZ_X - 0.08, 0, fz), boom], (0.05, 0.035), n, S.UNIQUE, "varnish", caps=(False, i < 2))
    m.tube2([throat + Vector((0, 0, 0.05)), peak + Vector((-0.12, 0, 0.16))], (0.04, 0.03), n, S.UNIQUE, "varnish", caps=(False, i < 2))
    tack, clew = Vector((MIZ_X - 0.12, 0, fz + 0.09)), boom + Vector((0.18, 0, 0.06))
    g = 5 if i == 0 else 1
    up = lambda u, v: (tack.lerp(clew, u)).lerp((throat - Vector((0.05, 0, 0.02))).lerp(peak, u), v) + Vector(
        (0, (0.24 * math.sin(math.pi * min(u * 1.1, 1)) * math.sin(math.pi * v) + 0.045 * math.sin(9 * u + 3 * v) * v) if g > 1 else 0, 0))
    for sgn in (1, -1):
        vs = [[m.v(up(a / g, b / g) + Vector((0, 0.006 * sgn, 0))) for b in range(g + 1)] for a in range(g + 1)]
        for a in range(g):
            for b in range(g):
                m.face([vs[a][b], vs[a + 1][b], vs[a + 1][b + 1], vs[a][b + 1]], "sail", (0, sgn, 0))


def hatch(m, i):
    x0, x1, w = HATCH
    z0 = deck_z(x0, w) - 0.05
    e, r = z0 + 0.34, z0 + 0.50
    ln = Vector((x1 - x0, 0, 0))
    for s in (1, -1):
        m.quad((x0, s * w, z0), ln, (0, 0, e - z0), "hatch", (0, s, 0), t0=0.6)
        m.quad((x0, 0, r), ln, (0, s * (w + 0.04), e - r), "hatch", (0, s * 0.2, 1))
    for x, n in ((x0, -1), (x1, 1)):
        p = [(x, -w, z0), (x, w, z0), (x, w, e), (x, 0, r), (x, -w, e)]
        m.tface(p, [S.uvr("hatch", q[1] + w, q[2] - z0) for q in p], (n, 0, 0))
    if i == 0:  # battens
        for x in (x0 + 0.06, (x0 + x1) / 2 - 0.05, x1 - 0.16):
            for s in (1, -1):
                m.quad((x, 0, r + 0.025), (0.1, 0, 0), (0, s * (w + 0.05), e - r), "hatch", (0, 0, 1), t0=0.0)
                for dx, nx in ((0.0, -1), (0.1, 1)):
                    m.quad((x + dx, 0, r - 0.005), (0, s * (w + 0.05), e - r), (0, 0, 0.03), "hatch", (nx, 0, 0))


def gear(m, lod, i):
    n = lod["cap_n"]
    # Capstan: turned timber, waisted, on an iron foot.
    c = Vector((CAPSTAN.x, 0, deck_z(CAPSTAN.x) - 0.02))
    prof = [(0.30, 0.0), (0.27, 0.09), (0.17, 0.2), (0.16, 0.42), (0.25, 0.55), (0.25, 0.64)]
    m.lathe(c, prof if i == 0 else [(0.30, 0.0), (0.16, 0.3), (0.25, 0.62)], n, S.UNIQUE, "varnish", caps=(False, True))
    # Winch at the mast's foot: a bed, two drums across the ship and their flanges.
    w = Vector((MAST_X - 0.38, 0, deck_z(MAST_X) - 0.01))
    if i == 0:
        for y in (-0.36, 0.30):
            m.box((w.x - 0.13, y, w.z), (w.x + 0.13, y + 0.06, w.z + 0.52), "iron", skip=("-z",))
        for y, l in ((-0.62, 0.26), (-0.3, 0.6), (0.36, 0.26)):
            m.lathe(w + Vector((0, y, 0.36)), [(0.15, 0.0), (0.09, 0.05), (0.09, l - 0.05), (0.15, l)], 8, "iron", caps=(True, True), axis=(0, 1, 0))
    else:
        m.box((w.x - 0.12, -0.55, w.z), (w.x + 0.12, 0.55, w.z + 0.45), "iron", skip=("-z",))
    # Derrick, stowed low to starboard on a crutch beside the hatch.
    a, b = Vector((MAST_X - 0.13, -0.05, dz(MAST_X, 1.0))), Vector((0.62, -1.42, dz(0.6, 0.98)))
    m.tube2([a, b], (0.075, 0.055), lod["spar"], S.UNIQUE, "varnish", caps=(True, True))
    if i == 0:
        m.lathe(Vector((MAST_X, 0, a.z - 0.1)), [(0.145, 0.0), (0.145, 0.2)], 8, "iron", caps=(True, True))
        m.lathe(Vector((MAST_X, 0, HOUNDS - 0.12)), [(0.125, 0.0), (0.125, 0.16)], 8, "iron", caps=(True, True))
        for s in (1, -1):
            m.tube2([(0.85, -1.33 + s * 0.2, dz(0.85, -0.05)), (0.85, -1.33 + s * 0.06, dz(0.85, 0.94))], (0.03, 0.03), 4, "iron", caps=(False, True))
        # The masthead lamp's bracket.
        m.box((MAST_X + 0.09, -0.05, HOUNDS + 0.7), (MAST_X + 0.24, 0.05, HOUNDS + 0.73), "iron")
        m.lathe(Vector((MAST_X + 0.17, 0, HOUNDS + 0.73)), [(0.06, 0), (0.06, 0.15), (0.03, 0.2)], 6, "iron", caps=(False, True))
        # Mooring bitts, fore and aft, and the stern bench.
        for x, y in ((6.15, 0.42), (6.15, -0.42), (-6.75, 1.05), (-6.75, -1.05)):
            m.lathe(Vector((x, y, dz(x, -0.02))), [(0.07, 0.0), (0.07, 0.3), (0.1, 0.33), (0.1, 0.38)], 6, "iron", caps=(False, True))
        hw = S.offset(H, -6.6, WALL_T)[1] - 0.05
        m.tbox((-6.55, -hw, dz(-6.4, 0.34)), (-6.2, hw, dz(-6.4, 0.4)), "varnish")


def dz(x, up):
    return deck_z(x) + up


def rig(m, lod, i):
    r, n = 0.011, lod["wire"]
    head = Vector((MAST_X, 0, HOUNDS - 0.04))
    m.tube(head, Vector((7.98, 0, S.zs(H, 8.0) + 0.15)), r, n, "iron")
    feet = [MAST_X - 0.95, MAST_X - 0.35] if i == 0 else [MAST_X - 0.7]
    for s in (1, -1):
        for x in feet:
            m.tube(head, Vector((x, s * (S.hb(H, x) - 0.05), S.zs(H, x) + 0.05)), r, n, "iron")
        m.tube(Vector((MIZ_X, 0, 5.9)), Vector((MIZ_X + 0.7, s * (S.hb(H, MIZ_X + 0.7) - 0.05), S.zs(H, MIZ_X + 0.7) + 0.05)), r, n, "iron")
        if i == 0:
            m.tube(Vector((FUN_X, s * FUN_R, 4.6)), Vector((FUN_X - 0.6, s * (S.hb(H, FUN_X) - 0.05), S.zs(H, FUN_X) + 0.05)), r, n, "iron")


def wheel_part(i):
    """The ship's wheel in its node frame: the hub at the origin, its axis along local X."""
    m = S.Mesh(P, SLOTS)
    lod, R = LOD[i], 0.36
    if i > 0:  # inside the closed wheelhouse there: a stand-in, never seen
        m.quad((-0.02, -0.3, -0.3), (0, 0.6, 0), (0, 0, 0.6), "ivar", (-1, 0, 0))
        m.quad((0.02, -0.3, -0.3), (0, 0.6, 0), (0, 0, 0.6), "ivar", (1, 0, 0))
    else:
        n = lod["rim"]
        prof = [(-0.018, R - 0.03), (0.018, R - 0.03), (0.018, R + 0.03), (-0.018, R + 0.03)]
        vs = [[m.v((x, r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n))) for x, r in prof] for k in range(n)]
        arc = 2 * math.pi * R / n
        exs = [(0, -1), (1, 0), (0, 1), (-1, 0)]
        wd = [0.036, 0.06, 0.036, 0.06]
        for k in range(n):
            am = 2 * math.pi * (k + 0.5) / n
            for j in range(4):
                q = [vs[k][j], vs[k][(j + 1) % 4], vs[(k + 1) % n][(j + 1) % 4], vs[(k + 1) % n][j]]
                s0, t = (k % 4) * arc, 0.07 * j
                uv = [S.uvr("ivar", s0, t), S.uvr("ivar", s0, t + wd[j]), S.uvr("ivar", s0 + arc, t + wd[j]), S.uvr("ivar", s0 + arc, t)]
                m.tface(q, uv, (exs[j][0], exs[j][1] * math.cos(am), exs[j][1] * math.sin(am)))
        for k in range(lod["spokes"]):
            a = 2 * math.pi * k / lod["spokes"]
            d = Vector((0, math.cos(a), math.sin(a)))
            m.tube2([d * 0.05, d * (R - 0.03)], (0.013, 0.013), 4, S.UNIQUE, "ivar", s0=0.1 * k)
            m.tube2([d * (R + 0.03), d * (R + 0.08), d * (R + 0.125)], (0.011, 0.018, 0.012), 4, S.UNIQUE, "ivar", caps=(False, True), s0=0.1 * k)
        m.lathe((-0.04, 0, 0), [(0.065, 0.0), (0.065, 0.11)], 12, "buff", caps=(True, False), axis=(1, 0, 0))
    o = m.obj(f"{P}_wheel_lod{i}", location=tuple(WHEEL))
    o["kind"] = "wheel"
    return o


def rudder_part(i):
    """The rudder in its node frame: the origin on the stock's axis at the water, its axis local Z."""
    m = S.Mesh(P, SLOTS)
    pts = [(0.0, KEEL_Z + 0.09), (-0.62, KEEL_Z + 0.14), (-0.78, -0.95), (-0.7, -0.45), (0.0, -0.36)]
    if i == 2:
        pts = [pts[0], pts[2], pts[4]]
    t = 0.035
    for s in (1, -1):
        m.face([(x, s * t, z) for x, z in pts], "red", (0, s, 0))
    if i < 2:
        for (x0, z0), (x1, z1) in zip(pts, pts[1:]):
            c = Vector(((x0 + x1) / 2 + 0.35, 0, (z0 + z1) / 2 + 0.9))
            m.face([(x0, t, z0), (x0, -t, z0), (x1, -t, z1), (x1, t, z1)], "red", -c)
        m.tube2([(0, 0, KEEL_Z + 0.04), (0, 0, 0.12)], (0.05, 0.05), 6 if i == 0 else 4, "iron", caps=(True, False))
    o = m.obj(f"{P}_rudder_lod{i}", location=(STOCK_X, 0, 0))
    o["kind"] = "rudder"
    return o


def propeller_part(i):
    """The propeller in its node frame: the hub at the origin, its axis along local X."""
    m = S.Mesh(P, SLOTS)
    r = 0.42
    for k in range(3 if i < 2 else 2):
        a = 2 * math.pi * k / (3 if i < 2 else 2) + 0.5
        d, w = Vector((0, math.cos(a), math.sin(a))), Vector((0, -math.sin(a), math.cos(a)))
        q = [d * 0.05 - w * 0.05 + Vector((0.05, 0, 0)), d * r * 0.7 - w * 0.17 + Vector((0.07, 0, 0)), d * r,
             d * r * 0.7 + w * 0.17 - Vector((0.07, 0, 0)), d * 0.05 + w * 0.05 - Vector((0.05, 0, 0))]
        if i == 2:
            q = [q[0], q[2], q[4]]
        nx = (q[1] - q[0]).cross(q[-1] - q[0]).normalized()
        m.face(q, "buff", nx)
        m.face([p - nx * 0.012 for p in q], "buff", -nx)
    if i < 2:
        m.lathe((-0.12, 0, 0), [(0.03, 0.0), (0.07, 0.08), (0.07, 0.26)], 6, "buff", caps=(True, False), axis=(1, 0, 0))
        m.tube2([(0.14, 0, 0), (0.34, 0, 0)], (0.045, 0.045), 6 if i == 0 else 4, "iron")
    o = m.obj(f"{P}_propeller_lod{i}", location=tuple(PROP))
    o["kind"] = "propeller"
    return o


def sockets(root):
    s = {
        "anchor-prop-0": (tuple(EYE), "seat"),
        "anchor-prop-1": ((FUN_X, 0.0, FUN_TOP), "smoke"),
        "anchor-prop-2": ((MAST_X, 0.0, MAST_TOP), "perch"),
        "anchor-prop-3": ((MIZ_X, 0.0, MIZ_TOP), "perch"),
        "anchor-prop-4": ((8.0, 0.0, 0.0), "wash"),
        "anchor-prop-5": (tuple(LAMP), "lamp"),
    }
    for name, (at, kind) in s.items():
        export.add_socket(name, at, root, 0.0, kind=kind)
    return {k: {"blender": list(v[0]), "kind": v[1]} for k, v in s.items()}


def outline(z=0.0, n=12):
    """The hull's plan at the rail and at the water, port half from bow to stern, runtime (x, z < 0 port)."""
    xs = [8.0 * math.cos(math.pi * k / n) for k in range(n + 1)]
    rail = [[round(x, 3), round(S.hb(H, x) + (CAP_OUT if 0 < k < n else 0), 3)] for k, x in enumerate(xs)]
    wl = [x for x in [-8 + 16 * k / 400 for k in range(401)] if S.zk(H, x) < 0 and S.y_at(H, x, 0) > 1e-3]
    keep = [wl[round((len(wl) - 1) * (1 - math.cos(math.pi * k / n)) / 2)] for k in range(n, -1, -1)]
    water = [[round(x, 3), round(S.y_at(H, x, 0.0), 3)] for x in keep]
    return {"railHalf": rail, "waterlineHalf": water}


def collider():
    """The hull alone, to the rail: the ship's box over it, without masts, sail or wheelhouse."""
    m = S.Mesh(P, SLOTS)
    m.box((-8.05, -(H["HB"] + CAP_OUT), KEEL_Z), (8.09, H["HB"] + CAP_OUT, S.zs(H, H["XS"]) + 0.05), "hull")
    src = m.obj("tmp_hull")
    c = B.box_collider(src, f"{P}_collider")
    bpy.data.objects.remove(src, do_unlink=True)
    return c


def view_checks(objs):
    """What stands in the player's eye: rays from it against LOD0 with its parts."""
    bpy.context.view_layer.update()
    vs, fs, sl = [], [], []
    for o in objs:
        base = len(vs)
        vs += [o.matrix_world @ v.co for v in o.data.vertices]
        for p in o.data.polygons:
            fs.append([base + v for v in p.vertices])
            sl.append(p.normal.copy())
    t = BVHTree.FromPolygons(vs, fs)

    def first(d, eye=EYE):
        d = Vector(d).normalized()
        o, run = eye.copy(), 0.0
        for _ in range(60):
            hit, _, fi, dist = t.ray_cast(o, d)
            if hit is None:
                return None
            run += dist
            if sl[fi].dot(d) < 0:
                return run
            o = hit + d * 1e-4
        return None

    def ang(az, el):
        a, e = math.radians(az), math.radians(el)
        return (math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e))
    clear = min(first(ang(a, 0)) or 99 for a in range(0, 360, 10))
    # The room at every height: nothing within 0.5 m of the eye's column over 0.95 m from the floor.
    body = []
    for h in (1.0, 1.25, 1.5, 1.65, 1.85):
        for a in range(0, 360, 10):
            v = first((math.cos(math.radians(a)), math.sin(math.radians(a)), 0), Vector((EYE.x, 0, FLOOR_Z + h)))
            body.append(v or 99)
    ahead = {el: first(ang(0, el)) for el in (0, -2, -4, -6, -8, -10, -15, -20, -25, -30)}
    # Share of the forward view (+-45 deg wide, level to 25 deg down) that the house itself blocks.
    cells = [(az, el) for az in range(-45, 46, 3) for el in range(-25, 9, 3)]
    blocked = sum(1 for az, el in cells if (first(ang(az, el)) or 99) < 1.9) / len(cells)
    masts = [az / 10 for az in range(-100, 101) if (first(ang(az / 10, 0)) or 99) < 6]
    return {"clearAtEyeM": round(clear, 3), "clearOverWaistM": round(min(body), 3),
            "aheadHitM": {str(k): round(v, 2) if v else None for k, v in ahead.items()},
            "houseShareOfForwardView": round(blocked, 3), "mastDegAtHorizon": [min(masts), max(masts)] if masts else None,
            "ceilingOverFloorM": round((first((0, 0, 1)) or 0) + 1.65, 3)}


def sweep_errors(body_obj, parts):
    """Turns each part through its whole travel and reports the first angle where its faces cut the body's.
    The rudder's stock and the shaft run into the hull by design, so faces within 0.12 m of the part's own
    axis are left out."""
    def tree(o, mat, axis=None):
        vs = [mat @ v.co for v in o.data.vertices]
        fs = [p.vertices for p in o.data.polygons
              if axis is None or max((o.data.vertices[v].co - axis * o.data.vertices[v].co.dot(axis)).length for v in p.vertices) > 0.12]
        return BVHTree.FromPolygons(vs, [tuple(f) for f in fs])
    still, errs = tree(body_obj, body_obj.matrix_world), []
    for o, axis, angles in zip(parts, ("X", "Z", "X"), (range(0, 45, 3), range(-35, 36, 5), range(0, 120, 6))):
        a = Vector((1, 0, 0) if axis == "X" else (0, 0, 1))
        for deg in angles:
            hits = tree(o, o.matrix_world @ Matrix.Rotation(math.radians(deg), 4, axis), a).overlap(still)
            if hits:
                errs.append(f"{o.name} at {deg} deg cuts {len(hits)} face pairs, body faces {sorted({b for _, b in hits})[:6]}")
                break
    return errs


def masks_and_bake(objs, out):
    """AO on the colour slots' islands (Cycles) and the hooks, over the painted rows' own masks."""
    size = paint.MASK
    skip = os.environ.get("HEXW_SKIP_BAKE") == "1"
    img = paint.trim_masks().reshape(size, size, 4)
    y0 = S.RESERVED[0] // 2
    img[y0:] = (0.8, 0.12, 0.0, 0.85)
    ao = None
    if not skip:
        bake.setup_cycles(samples=B.SAMPLES)
        scn = bpy.context.scene
        scn.world = scn.world or bpy.data.worlds.new(P)
        scn.world.light_settings.distance = 0.6
        im = bake.new_image(f"{P}.ao", size, non_color=True)
        for grp in range(3):
            own = [o for o in objs if o.name.endswith(f"lod{grp}")]
            for o in own:
                # A part's shadow must not lie on the body, which stays when the part turns.
                bake.bake_to(o, "AO", im, margin=2, clear=o is objs[0])
        tmp = bake.save_png(im, str(out / f"{P}.ao.tmp.png"))
        _, px = bake.load_png(tmp)
        os.remove(tmp)
        ao = px.reshape(size, size, 4)[:, :, 0]
    stats, low = {}, 0
    hooks = [hk for _, _, hk in SLOTS.values()]
    for o in objs:
        me = o.data
        me.calc_loop_triangles()
        uv = me.uv_layers["UVMap"].data
        for t in me.loop_triangles:
            if t.material_index == 0:
                continue
            tri = np.array([uv[li].uv[:] for li in t.loops]) * size
            c = o.matrix_world @ sum((me.vertices[v].co for v in t.vertices), Vector()) / 3
            room = HX0 < c.x < HX1 and abs(c.y) < HY and FLOOR_Z <= c.z < EAVE + 0.02 and "lod0" in o.name
            r, g, night = hooks[t.material_index]
            if room:
                r, g = 0.02, 0.05
            iy, ix = paint.raster(tri, size, 0.9)
            a = np.full(len(iy), 0.8) if ao is None else ao[iy, ix]
            if ao is not None:
                good = a > 0.02
                fallback = float(np.median(a[good])) if good.any() else 0.5
                low += int((~good).sum())
                a = np.where(good, a, fallback)
            img[iy, ix] = np.stack([np.full(len(iy), r), np.full(len(iy), g), np.full(len(iy), night), a], 1)
            stats.setdefault(me.materials[t.material_index].name, []).append(float(np.mean(a)) if len(a) else 1.0)
    bake.write_png(size, img.reshape(-1, 4).astype(np.float32), str(out / f"{P}.masks.png"))
    return {"aoMeanBySlot": {k: round(float(np.mean(v)), 3) for k, v in sorted(stats.items())},
            "aoLowTexels": low}, skip


def main():
    out = B.out_dir()
    out.mkdir(parents=True, exist_ok=True)
    draft = os.environ.get("HEXW_SHIP_DRAFT") == "1"
    scene.reset_scene(P)
    root = scene.empty(P)
    B.make_materials(P, SLOTS)
    bodies = [body(i) for i in range(3)]
    parts = [[wheel_part(i), rudder_part(i), propeller_part(i)] for i in range(3)]
    bpy.context.view_layer.update()
    tris = [geom.tri_count(b) + sum(geom.tri_count(o) for o in parts[i]) for i, b in enumerate(bodies)]
    objs = [o for i in range(3) for o in (bodies[i], *parts[i])]
    split = {o.name: geom.tri_count(o) for o in objs}
    print(f"{P}: tris per LOD {tris} ({tris[1] / tris[0]:.3f}, {tris[2] / tris[0]:.3f}) {split}")
    by_slot = {}
    for p in bodies[0].data.polygons:
        n = bodies[0].data.materials[p.material_index].name
        by_slot[n] = by_slot.get(n, 0) + 1
    print(f"{P}: LOD0 body by slot {by_slot}")
    view = view_checks([bodies[0], *parts[0]])
    print(f"{P}: view {json.dumps(view)}")
    sweep = sweep_errors(bodies[0], parts[0])
    print(f"{P}: part sweeps {sweep or 'clear'}")
    assert draft or not sweep, sweep
    zs = [(o.matrix_world @ v.co).z for o in objs for v in o.data.vertices]
    xs = [(o.matrix_world @ v.co).x for o in objs[:4] for v in o.data.vertices]
    ys = [(o.matrix_world @ v.co).y for o in objs[:4] for v in o.data.vertices]
    geometry = {"lengthOverallM": max(xs) - min(xs), "hullLengthM": 16.0, "beamM": max(ys) - min(ys), "draftM": -min(zs),
                "topM": max(zs), "foremastTopM": MAST_TOP, "funnelTopM": FUN_TOP, "bow": "+x", "waterlineZ": 0.0,
                "deckZ": {str(x): round(deck_z(x), 3) for x in (-7, -5, -3, -1, 0, 1, 3, 5, 7)},
                "wheelhouse": {"floorZ": FLOOR_Z, "outside": [HX0, HX1, -HY, HY], "sillZ": SILL, "headZ": HEAD,
                               "pillarM": POST, "eye": list(EYE)}, "outline": outline()}
    print(f"{P}: geometry {json.dumps(geometry)}")
    assert -min(zs) <= 1.6, min(zs)
    budgets.check(tuple(tris), "hero", P)
    assert draft or tris[0] <= 4000, tris
    assert draft or view["clearOverWaistM"] >= 0.5, view

    ppm = S.pack_colour_islands(objs, {o.name: (1.0, 0.5, 0.35)[int(o.name[-1])] for o in objs})
    dens = {}
    me = bodies[0].data
    for o in (bodies[0], *parts[0]):
        for p in o.data.polygons:
            t = [np.array(o.data.uv_layers["UVMap"].data[li].uv) for li in p.loop_indices]
            a = abs(S.cross2(t[1] - t[0], t[2] - t[0])) / 2
            if a > 1e-12 and p.area > 1e-9:
                dens.setdefault(o.data.materials[p.material_index].name, []).append(math.sqrt(a / p.area) * S.ATLAS)
    density = {k: {"median": round(float(np.median(v)), 1), "p05": round(float(np.percentile(v, 5)), 1), "min": round(min(v), 1)}
               for k, v in sorted(dens.items())}
    low = [(o.name, tuple(round(c, 2) for c in p.center), round(p.area, 4)) for o in (bodies[0], *parts[0]) for p in o.data.polygons
           if p.material_index == 0 and S.face_density(o, p) < 150]
    print(f"{P}: {len(low)} plank faces under 150 px/m {low[:12]}")
    print(f"{P}: density on {S.ATLAS} px {density}; colour islands {ppm:.1f} px/m")
    assert draft or (density[f"{P}_planks"]["median"] >= 256 and density[f"{P}_planks"]["min"] >= 120), density
    signature = bake.receiver_signature(objs)
    paint.write_maps(P, out)
    stats, skipped = masks_and_bake(objs, out)
    print(f"{P}: masks {stats}")

    for o in objs:
        o.parent = root
    collider().parent = root
    socks = sockets(root)
    parts_rep = {"wheel": {"pivotBlender": list(WHEEL), "axisLocal": [1, 0, 0], "kind": "wheel"},
                 "rudder": {"pivotBlender": [STOCK_X, 0, 0], "axisLocal": [0, 0, 1], "kind": "rudder", "swingDeg": 35},
                 "propeller": {"pivotBlender": list(PROP), "axisLocal": [1, 0, 0], "kind": "propeller"}}
    export.export_glb(root, str(out / f"{P}.glb"))
    rep = export.write_export_report(str(out / "export-report.json"), root, P, __file__, budget_class="hero")
    rep["lodTris"] = {f"{P}_lod{i}": t for i, t in enumerate(tris)}
    rep.update(partTris=split, parts=parts_rep, geometry=geometry, anchors=socks, pngFallbackSize={"albedo": 1024})
    (out / "export-report.json").write_text(json.dumps(rep, indent=2, sort_keys=True) + "\n")
    bake.write_bake_report(
        str(out / "bake-report.json"), receiverSignature=signature, device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"),
        samples=B.SAMPLES, marginPx=2, aoDistanceM=0.6, colourSource="numpy paint of the trim rows (no colour bake)",
        channels={"albedo": {"size": S.ATLAS, "colorspace": "srgb"}, "normal": {"size": paint.HALF, "colorspace": "linear"},
                  "orm": {"size": paint.HALF, "colorspace": "linear"}, "masks": {"size": paint.MASK, "colorspace": "linear"}},
        texelDensityPxPerM=density, colourIslandPxPerM=ppm, maskStats=stats, lodTris=tris, geometry=geometry, parts=parts_rep,
        view=view, lod2Drops={f"{P}_lamp_glass": "the wheelhouse lamp's glass is 0.1 m across and inside the closed house: under a pixel (0.31 m) at 400 m"},
        skipped=skipped)


main()
