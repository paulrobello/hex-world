"""The stone between a road tunnel's portal and its first bore (owner 2026-12-23, TJQ3): while the tunnel is
complete the runtime hides the portal's faded barrel and dark lining (`_back` slots), and road_tunnel_bore's
lining runs on past its cell edge through the portal to the back of the ring stones, on an `_open` slot per end that
the runtime shows only next to a portal. This is that surface's geometry, shared by the piece that draws it
(_road_tunnel_bore.py) and by the portal's own ray check (_tunnel_portal_open.py).

Frame: d is the distance (m) from the shared cell edge into the portal, (s, h) as in _tunnel_portal.py."""
from __future__ import annotations

import math

import _tunnel_portal as tp

COL0 = 2.0 * tp.X_E / 12.0  # one LOD0 lining column (_road_tunnel_bore.COL0)
D_WRAP = COL0 / 2  # where the panel's u wraps: the cell edge is the middle of a column
# LOD1's lip: a collar behind the ring, facing out. A camera before the portal is nearer to it than to the bore, so for
# some metres the portal is at LOD0 and the bore at LOD1, whose coarser arch leaves a gap inside the ring.
LIP = 0.2


def depth(lod):
    """How far the stone reaches into the portal: to the ring's soffit, or to its front in LOD2, which has none."""
    return tp.X_E - (tp.X_F + tp.SOFFIT if lod < 2 else tp.X_F - tp.V_PROUD)


def stations(lod):
    """The d of the stone's cross-sections."""
    return [0.0, D_WRAP, depth(lod)] if lod < 2 else [0.0, depth(lod)]


def lip_point(s, h):
    """The lining's point (s, h) moved LIP out of the opening."""
    if h <= tp.J + 1e-9:
        return (s + math.copysign(LIP, s), h)
    n = tp.normal(math.atan2((h - tp.J) / tp.B, s / tp.A))
    return (s + LIP * n[0], h + LIP * n[1])


def portal_tris(lod):
    """The stone's triangles in the portal's frame, facing into the opening."""
    prof = [(tp.A, -tp.BURY)] + tp.arch_line(lod) + [(-tp.A, -tp.BURY)]
    x0, x1 = tp.X_E, tp.X_E - depth(lod)
    out = []
    for p, q in zip(prof, prof[1:]):
        a, b, c, e = (x0, *p), (x0, *q), (x1, *q), (x1, *p)
        out += [(a, b, c), (a, c, e)]
    return out
