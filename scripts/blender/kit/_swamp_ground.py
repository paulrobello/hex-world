"""Shared geometry and colour of the swamp ground: swamp_base, swamp_pool_base and the swamp_swamp_edge
family. The scheme is the desert's and the tundra's (`_desert_ground.py`, whose helpers it reuses through
its module globals): a level outer band, contours alike at all six corner rays, and one overlay for every
edge with a variant per open corner. Both bases share the slots swamp_rim, swamp_edge, swamp_peat and
swamp_skirt, so either kind of tile joins the other; the pool base adds swamp_bed.

**The shader draws the ground.** Moss over peat is world-space noise (`kit_common.wesl` `bog`, manifest
`"bog": true` on the peat set), so it runs on across tiles and overlays. COLOR_0 on the peat set's slots
therefore carries no colour: R is the moss bias (0.5 leaves the noise alone, 1 is all moss), G the pool bed
(1 is bare wet mud), A runs from 0 at RIM_DARK, the one colour where the grass and peat sets meet, to 1 on
open ground; between them the shader draws tall dark grass in patches.

**The pools** (swamp_pool_base) follow the engine's bed (`hex_play::water::tiles::still_pools_height`,
water contract 3c), discs mirrored in `data/tiles/swamp_pool.ron`."""
import math

import numpy as np

import _desert_ground as D

A, REPO = D.A, D.REPO
smooth, border_distance = D.smooth, D.border_distance
FLAT = 3.4  # the cap is level this far inside the border

# Distances from the border (m): grass to RIM, grass turning dark over BAND, peat fading in over FADE.
# WOBBLE scales the desert's waves on them (`grass::SwampRim` holds the same four).
RIM, BAND, FADE, WOBBLE = 0.80, 0.45, 1.45, 0.75
D.RIM, D.BAND, D.FADE = RIM, BAND, FADE
D.D_END = 3.35  # the overlay's reach

GRASS_MEAN = D.GRASS_MEAN
RIM_DARK = np.array([0.088, 0.182, 0.028])  # `kit_common.wesl` BOG_RIM, checked by kit_material.rs

SNOW_PEAT, WET_PEAT, WET_BED = 1.0, 0.35, 0.05  # masks R and G: full snow; peat is wet already


def contours(phi):
    """(rim, change, peat): where the grass ends, the sets change and the open peat starts (m)."""
    w = WOBBLE * D.window(phi)
    rim = RIM + w * (0.34 * np.sin(5 * phi + 1.3) + 0.20 * np.sin(11 * phi + 0.4) + 0.12 * np.sin(23 * phi + 2.1))
    change = rim + BAND + 0.2 * w * np.sin(7 * phi + 0.7)
    return rim, change, change + FADE


# --- the pools ----------------------------------------------------------------------------------
# Discs (runtime x, z, waterline radius); one pool is the discs that overlap. Three pools, as ref-1.
WATERLINE = -0.16  # m, relative to the tile's level
DEPTH_PER_M = 0.14  # depth at a disc's centre over its radius: every shore has the same slope, twice this
POOLS = ((-6.0, 1.6, 2.3), (-4.3, -0.4, 2.0), (-6.6, -1.2, 1.7), (-3.0, -2.2, 1.0), (-4.4, 3.3, 1.2),
         (6.3, -2.5, 1.9), (7.0, -0.2, 1.7), (5.0, 0.6, 1.4), (4.0, 2.7, 1.6), (2.3, 4.4, 1.3), (1.0, 5.6, 0.9),
         (0.9, -6.4, 1.5), (-0.7, -7.2, 1.1), (2.3, -5.4, 0.9))
BLEND = 0.25  # `STILL_BLEND`
SHORE_EXACT = 0.3  # `STILL_SHORE_EXACT`
BANK_CURVE = 0.08  # `STILL_BANK_CURVE`
BED_PAST = 0.18  # the swamp_bed slot runs this far (m) past the waterline
BANK_RUN = 1.0  # from the exact shore to the ground round it


def depth_of(r):
    return round(DEPTH_PER_M * r, 3)


def pool_past(x, y):
    """How far (m) a Blender (x, y) lies past the nearest waterline, negative over the water."""
    return np.min([np.hypot(x - px, y + pz) - r for px, pz, r in POOLS], axis=0)


def pool_bed(x, y):
    """`still_pools_height`, before the cap at the tile's level."""
    out = None
    for px, pz, r in POOLS:
        q, d = np.hypot(x - px, y + pz), depth_of(r)
        past = q - r
        curve = np.maximum(past - SHORE_EXACT, 0.0)
        b = np.where(q <= r, WATERLINE - d * (1.0 - (q / r) ** 2),
                     WATERLINE + 2.0 * d / r * past + BANK_CURVE * curve * curve)
        if out is None:
            out = b
        else:
            h = np.maximum(BLEND - np.abs(out - b), 0.0) / BLEND
            out = np.minimum(out, b) - 0.25 * BLEND * h * h
    return out


def shore_moss(x, y):
    """0..1 along the shores: 1 where the bank is a soft moss roll, 0 where bare peat runs into the water."""
    n = np.sin(1.05 * x + 0.6 * y + 0.9) + 0.7 * np.sin(1.7 * y - 0.8 * x + 2.2) + 0.4 * np.sin(2.9 * x + 1.3)
    return smooth(-1.4, -0.4, n)


# --- the relief ---------------------------------------------------------------------------------
# (centre x, y, half length, half width, yaw deg, height), Blender metres: low mounds between the pools.
MOUNDS = {
    "swamp_pool_base": ((1.2, 1.3, 2.7, 2.0, 40.0, 0.46), (-2.6, 5.6, 2.8, 1.8, -20.0, 0.28),
                        (-1.6, -4.4, 3.0, 2.0, 15.0, 0.34), (6.4, 5.8, 2.4, 1.6, -35.0, 0.24),
                        (6.6, -5.0, 2.2, 1.6, 30.0, 0.24), (-7.4, 5.4, 1.8, 1.4, 40.0, 0.18),
                        (-6.8, -6.0, 2.0, 1.5, -30.0, 0.22)),
    "swamp_base": ((1.4, 2.0, 3.2, 2.2, 35.0, 0.44), (-3.6, 4.4, 3.0, 2.0, -20.0, 0.32),
                   (-4.4, -2.6, 3.1, 2.1, 15.0, 0.38), (6.4, 4.2, 2.4, 1.8, -40.0, 0.26),
                   (4.6, -4.4, 3.0, 1.9, 30.0, 0.34), (-0.2, -7.4, 2.4, 1.6, -5.0, 0.24),
                   (8.4, -1.0, 1.8, 2.2, 10.0, 0.22), (-8.6, 1.6, 1.8, 2.2, 0.0, 0.22)),
}
# Wet hollows between them (centre x, y, radius, depth).
HOLLOWS = {
    "swamp_pool_base": (),
    "swamp_base": ((-0.9, -1.0, 2.4, 0.11), (5.0, 0.0, 2.0, 0.09), (-6.6, -6.0, 1.7, 0.08), (0.8, 6.6, 2.0, 0.09),
                   (-7.2, 5.6, 1.6, 0.07)),
}
LIFT_RUN = 1.4


def relief(piece, x, y):
    """The ground (m): 0 over the outer FLAT metres."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    z = np.zeros_like(x + y)
    for cx, cy, a, b, yaw, h in MOUNDS[piece]:
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        u, v = ((x - cx) * c + (y - cy) * s) / a, (-(x - cx) * s + (y - cy) * c) / b
        r2 = np.clip(u * u + v * v + 0.14 * np.sin(3.0 * u + cx) * v, 0.0, 1.0)
        z = np.hypot(z, h * (1.0 - r2) ** 1.6)
    for hx, hy, r, d in HOLLOWS[piece]:
        z = z - d * (1.0 - smooth(0.25 * r, r, np.hypot(x - hx, y - hy)))
    z = z * smooth(FLAT, FLAT + LIFT_RUN, border_distance(x, y))
    if piece == "swamp_pool_base":
        past = pool_past(x, y)
        t = smooth(SHORE_EXACT, SHORE_EXACT + BANK_RUN, past)
        roll = 0.15 * shore_moss(x, y) * smooth(SHORE_EXACT, 0.8, past) * (1.0 - smooth(0.85, 1.9, past)) \
            * smooth(FLAT, FLAT + 0.5, border_distance(x, y))
        bed = pool_bed(x, y)
        z = np.where(past < SHORE_EXACT + BANK_RUN, np.minimum(bed, 0.05) * (1.0 - t) + z * t, z) + roll
    return z


def slope(piece, x, y, e=1e-3):
    return (float(relief(piece, x + e, y) - relief(piece, x - e, y)) / (2 * e),
            float(relief(piece, x, y + e) - relief(piece, x, y - e)) / (2 * e))


# --- the colour field ---------------------------------------------------------------------------
def field(d, rim, change, peat):
    """(grass set's target colour, its detail, the peat's weight, peatiness 0..1) at distance d."""
    a, b = smooth(rim, change, d), smooth(change, peat, d)
    return GRASS_MEAN + (RIM_DARK - GRASS_MEAN) * a[..., None], 1.0 - a, b, 0.5 * (a + b)


def ground_color(piece, x, y, lines):
    """COLOR_0 (n, 4) of the peat set's vertices: moss bias, pool bed, 0, weight."""
    d = border_distance(x, y)
    bias, bed = np.full_like(d, 0.5), np.zeros_like(d)
    if piece == "swamp_pool_base":
        past = pool_past(x, y)
        bank = shore_moss(x, y) * smooth(0.0, 0.25, past) * (1.0 - smooth(1.0, 2.2, past))
        bias = bias + (0.5 * bank - 0.35 * (1.0 - shore_moss(x, y)) * (1.0 - smooth(0.3, 1.2, past))) \
            * smooth(FLAT, FLAT + 0.6, d)
        bed = 1.0 - smooth(0.0, 0.2, past)
    return np.stack([np.clip(bias, 0, 1), bed, 0 * d, field(d, *lines)[2]], 1)


def rim_color(x, y, lines):
    """COLOR_0 (n, 4) of the grass set's edge slot (untinted in the manifest: it only darkens)."""
    col, detail, _, _ = field(border_distance(x, y), *lines)
    return np.concatenate([np.minimum(col / GRASS_MEAN, 1.0), detail[:, None]], 1)


def masks_field(d, lines):
    """(snow, wetness): the meadow's plain ground on the rim, peat inside."""
    s = field(d, *lines)[3]
    return 1.0 + (SNOW_PEAT - 1.0) * s, 0.6 + (WET_PEAT - 0.6) * s


def check():
    """The invariants the engine rests on: the bed exact at the shore, dry ground over the water everywhere
    else, and every bank inside the level band."""
    g = np.linspace(-14.0, 14.0, 561)
    x, y = (v.ravel() for v in np.meshgrid(g, g))
    inside = border_distance(x, y) > 0.0
    x, y = x[inside], y[inside]
    past, h, d = pool_past(x, y), relief("swamp_pool_base", x, y), border_distance(x, y)
    near = past <= SHORE_EXACT
    err = float(np.abs(h[near] - np.minimum(pool_bed(x, y)[near], 0.0)).max())
    # Past the shore, clear of the blend's tuck round two discs' meeting point.
    low = float(h[(past > 0.35)].min())
    reach = float(d[past < SHORE_EXACT + BANK_RUN].min())
    assert err < 1e-6, f"the bed leaves the engine's by {err:.4f} m"
    assert low > WATERLINE + 0.02, f"dry ground at {low:.3f} m, water at {WATERLINE}"
    assert reach > FLAT, f"a bank {reach:.2f} m from the border, the level band is {FLAT}"
    dry = float(relief("swamp_base", x, y).min())
    return {"bedErrM": round(err, 6), "lowestDryM": round(low, 3), "bankBorderM": round(reach, 2),
            "deepestM": round(float(h.min()), 3), "topM": round(float(h.max()), 3), "openLowestM": round(dry, 3)}
