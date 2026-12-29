"""The painted trim rows of `ship_drifter`'s atlas (layout in `_ship.py`): albedo, tangent normal, ORM and
the rows' share of the masks, drawn in numpy from board layouts, so every map comes from one height field."""
import math

import numpy as np

import _ship as S
from lib import bake

HALF = 1024
MASK = 1024


def noise(rng, shape, sx, sy):
    """Smooth noise in about [-1, 1] with feature sizes sx, sy (px) along the columns and rows."""
    h, w = shape
    f = np.fft.rfft2(rng.standard_normal((h, w)))
    ky, kx = np.fft.fftfreq(h)[:, None], np.fft.rfftfreq(w)[None, :]
    n = np.fft.irfft2(f * np.exp(-2 * ((kx * sx) ** 2 + (ky * sy) ** 2) * math.pi), s=(h, w))
    return np.clip(n / (n.std() + 1e-9) / 2.2, -1.3, 1.3)


def boards(rng, shape, width, seam, butt=None, across=False):
    """Boards along the columns (or up the rows): (id per texel, distance to the nearest seam in m)."""
    h, w = shape
    y, x = np.mgrid[0:h, 0:w] / S.PPM
    a, l = (x, y) if across else (y, x)
    k = np.floor(a / width).astype(int)
    d = np.minimum(a - k * width, (k + 1) * width - a)
    ident = k * 101
    if butt:
        n = k.max() + 1
        off = np.array([(i * 0.381966 % 1.0) * butt for i in range(n)])
        j = np.floor((l + off[k]) / butt).astype(int)
        e = (l + off[k]) - j * butt
        d = np.minimum(d, np.minimum(e, butt - e))
        ident = ident + j
    return ident, d, np.clip(1 - d / seam, 0, 1)


def tone(rng, ident, amount):
    u, inv = np.unique(ident, return_inverse=True)
    return (rng.uniform(-1, 1, len(u)) * amount)[inv].reshape(ident.shape)


def patch(name, rng, shape):
    """(albedo linear rgb, height m, roughness, cavity AO, snow R, wetness G, masks A)."""
    h, w = shape
    y, x = np.mgrid[0:h, 0:w] / S.PPM
    across = name in ("ext", "int")
    grain = noise(rng, shape, 2, 60) if across else noise(rng, shape, 60, 2)
    fine = noise(rng, shape, 1.2, 14) if across else noise(rng, shape, 14, 1.2)
    blot = noise(rng, shape, 90, 70)
    rgb = lambda c: np.ones((h, w, 3)) * np.array(c)
    snow, wet, amb = 1.0, 0.3, 1.0
    if name in ("deck", "floor", "hatch"):
        width, base, sm, butt = {"deck": (0.115, (0.45, 0.285, 0.135), 0.0055, 3.1), "floor": (0.13, (0.30, 0.18, 0.085), 0.004, None),
                                 "hatch": (0.17, (0.27, 0.235, 0.19), 0.007, None)}[name]
        ident, d, sl = boards(rng, shape, width, sm, butt)
        v = 1 + tone(rng, ident, 0.13) + 0.10 * grain + 0.07 * fine + 0.07 * blot
        col = rgb(base) * v[..., None]
        if name == "hatch":
            worn = np.clip(blot * 1.6 - 0.5 + 0.4 * grain, 0, 1)[..., None]
            col = col * (1 - 0.55 * worn) + rgb((0.36, 0.13, 0.07)) * 0.55 * worn
        dirt = np.clip(1 - d / 0.02, 0, 1) * 0.16
        col *= (1 - dirt)[..., None]
        col = col * (1 - sl[..., None]) + rgb((0.022, 0.018, 0.015)) * sl[..., None]
        height = -0.0025 * sl - 0.0009 * np.clip(1 - d / 0.014, 0, 1) ** 2 + 0.00022 * grain + 0.00018 * fine
        rough = 0.74 + 0.06 * blot + 0.05 * grain
        ao = 1 - 0.45 * sl
        if name == "floor":
            snow, wet, amb = 0.0, 0.05, 0.85
    elif name in ("timber", "varnish", "cover", "ivar"):
        width = {"timber": 0.15, "varnish": 9.0, "cover": 9.0, "ivar": 9.0}[name]
        base = {"timber": (0.33, 0.125, 0.032), "varnish": (0.36, 0.15, 0.042), "cover": (0.30, 0.135, 0.045), "ivar": (0.30, 0.12, 0.035)}[name]
        ident, d, sl = boards(rng, shape, width, 0.005, 3.7 if name == "timber" else None)
        if width > 1:
            sl = sl * 0
        v = 1 + tone(rng, ident, 0.1) + 0.20 * grain + 0.20 * fine + 0.12 * blot
        col = rgb(base) * v[..., None]
        col = col * (1 - 0.85 * sl[..., None])
        height = -0.002 * sl + 0.00010 * grain
        rough = 0.36 + 0.07 * blot + 0.05 * grain
        ao = 1 - 0.4 * sl
        if name == "ivar":
            snow, wet, amb = 0.0, 0.05, 1.0
        else:
            wet = 0.15
    elif name in ("ext", "int", "ceil"):
        inner = name != "ext"
        ident, d, sl = boards(rng, shape, 0.10 if name != "ceil" else 0.13, 0.005, None, across)
        base = (0.66, 0.65, 0.60) if not inner else (0.74, 0.72, 0.64)
        col = rgb(base) * (1 + tone(rng, ident, 0.03) + 0.025 * grain + 0.05 * blot)[..., None]
        if name == "ext":  # rust-brown runs gather low on the boards
            run = np.clip(noise(rng, shape, 5, 130) * 1.3 - 0.75, 0, 1) * np.clip(1 - y / 0.7, 0, 1)
            col = col * (1 - 0.35 * run[..., None]) + rgb((0.30, 0.20, 0.11)) * 0.35 * run[..., None]
        col *= (1 - 0.62 * sl)[..., None]
        height = -0.0028 * sl + 0.00008 * fine
        rough = 0.5 + 0.05 * blot
        ao = 1 - 0.5 * sl
        wet = 0.15
        if inner:
            snow, wet, amb = 0.0, 0.05, 0.92
    elif name == "bulwark":
        ident, d, sl = boards(rng, shape, 0.145, 0.005)
        col = rgb((0.66, 0.65, 0.60)) * (1 + 0.025 * grain + 0.05 * blot)[..., None]
        port = (np.abs((x + 0.45) % 0.9 - 0.45) < 0.15) & (y > 0.03) & (y < 0.085)  # freeing ports, every 0.9 m
        height = -0.0025 * sl + 0.00008 * fine
        rust = np.clip(noise(rng, shape, 6, 60) - 0.55, 0, 1) * np.clip(1 - y / 0.4, 0, 1)
        col = col * (1 - 0.4 * rust[..., None]) + rgb((0.27, 0.13, 0.06)) * 0.4 * rust[..., None]
        ao = (1 - 0.4 * sl) * (0.72 + 0.28 * np.clip(y / 0.12, 0, 1))
        col *= (1 - 0.45 * sl)[..., None]
        col = np.where(port[..., None], 0.02, col)
        rough = 0.5 + 0.05 * blot
        wet = 0.15
    else:  # dark panes
        col = rgb((0.02, 0.026, 0.032)) * (1 + 0.2 * blot)[..., None]
        bar = np.clip((0.045 - np.abs((x + 0.24) % 0.483 - 0.2415)) / 0.004, 0, 1)
        col = col * (1 - bar[..., None]) + rgb((0.36, 0.15, 0.042)) * bar[..., None]
        height, rough, ao = 0.004 * bar, 0.2 + 0.2 * bar, np.ones(shape)
        snow = 0.3
    return col, height, rough * np.ones(shape), ao * np.ones(shape), snow, wet, amb


_cache = {}


def rows():
    """The atlas at full size: albedo, normal, ORM and masks of the trim rows (Blender pixel order)."""
    if _cache:
        return _cache
    n = S.ATLAS
    alb = np.ones((n, n, 3)) * 0.3
    nrm = np.zeros((n, n, 3)) + (0.5, 0.5, 1.0)
    orm = np.zeros((n, n, 3)) + (1.0, 0.6, 0.0)
    msk = np.zeros((n, n, 4)) + (0.8, 0.12, 0.0, 0.85)
    bits = [p for p in S.PATCH if p not in ("house", "misc")]
    for i, name in enumerate(bits):
        row, s0, t0, ls, ht = S.PATCH[name]
        h, w = math.ceil(ht * S.PPM), math.ceil(ls * S.PPM)
        col, height, rough, ao, snow, wet, amb = patch(name, np.random.default_rng(8100 + i), (h, w))
        gy, gx = np.gradient(height, 1 / S.PPM)
        nn = np.stack([-gx, -gy, np.ones_like(gx)], 2)
        nn /= np.linalg.norm(nn, axis=2, keepdims=True)
        # Each patch runs on into its half of the gutter, edge texel repeated.
        y0, x0 = S.ROWS[row][0] + round(t0 * S.PPM), 4 + round(s0 * S.PPM)
        g = S.GUT // 2
        ya, yb, xa, xb = max(y0 - g, 0), min(y0 + h + g, n), max(x0 - g, 0), min(x0 + w + g, n)
        iy = np.clip(np.arange(ya, yb) - y0, 0, h - 1)
        ix = np.clip(np.arange(xa, xb) - x0, 0, w - 1)
        at = np.ix_(iy, ix)
        sl = (slice(ya, yb), slice(xa, xb))
        alb[sl] = np.clip(col, 0.004, 0.95)[at]
        nrm[sl] = (nn * 0.5 + 0.5)[at]
        orm[sl] = np.stack([ao, np.clip(rough, 0.05, 1), np.zeros_like(ao)], 2)[at]
        msk[sl] = (snow, wet, 0.0, amb)
    _cache.update(alb=alb, nrm=nrm, orm=orm, msk=msk)
    return _cache


def down(a, k=2):
    h, w, c = a.shape
    return a.reshape(h // k, k, w // k, k, c).mean((1, 3))


def rgba(a):
    a = a if a.shape[2] == 4 else np.concatenate([a, np.ones((*a.shape[:2], 1))], 2)
    return a.reshape(-1, 4).astype(np.float32)


def to_srgb(a):
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * np.maximum(a, 1e-9) ** (1 / 2.4) - 0.055)


def write_maps(piece, out):
    r = rows()
    bake.write_png(S.ATLAS, rgba(to_srgb(r["alb"])), str(out / f"{piece}.albedo.png"), non_color=False)
    n = down(r["nrm"]) * 2 - 1
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    bake.write_png(HALF, rgba(n * 0.5 + 0.5), str(out / f"{piece}.normal.png"))
    bake.write_png(HALF, rgba(down(r["orm"])), str(out / f"{piece}.orm.png"))


def trim_masks():
    return down(rows()["msk"])


def raster(tri, size, reach):
    """Texel rows and columns whose centres lie within `reach` px of the triangle (px coordinates)."""
    e1, e2 = tri[1] - tri[0], tri[2] - tri[0]
    area2 = e1[0] * e2[1] - e1[1] * e2[0]
    lo = np.clip(np.floor(tri.min(0) - reach).astype(int), 0, size - 1)
    hi = np.clip(np.ceil(tri.max(0) + reach).astype(int), 0, size - 1)
    xs, ys = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
    if abs(area2) < 1e-12:
        return ys.ravel()[:0], xs.ravel()[:0]
    ok = np.ones(xs.shape, bool)
    for i in range(3):
        a, b = tri[i], tri[(i + 1) % 3]
        e = b - a
        ok &= (e[0] * (ys + 0.5 - a[1]) - e[1] * (xs + 0.5 - a[0])) / max(np.hypot(*e), 1e-9) * np.sign(area2) >= -reach
    return ys[ok], xs[ok]
