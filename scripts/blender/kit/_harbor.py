"""Harbour family (P6 coast tile): the harbour works of `data/tiles/harbor.ron`, after the owner-approved
references assets-source/refs/harbor (PQ13 O1, 2026-12-20: ref-1 for the plan, a curved granite
breakwater round a basin, a jetty, a slipway and a whitewashed store; ref-2 for the stonework and the
timber). The store is the approved `house_cottage_b`, placed by the tile as a second hero; boats stay
runtime agents, and crates, pots, barrels and nets would be runtime scatter (none exist yet).

The tile is `beach_base` with the lighthouse's sockets (O O B G G B): the only coast bed with two
adjacent ocean edges and grass opposite, already held to the coast profile (water contract §3). This
piece stands on it in the tile frame (pivot at the hex centre, yaw 0, `walk: Some(Ground)`), so its
up-facing faces join the tile's ground for the walker, the scatter and the play grass.

Frame: Blender (x, y, z) exports as runtime (x, z, -y). The coast frame is (s, a): s seaward along the
beach profile's normal (`_beach.seaward("straight", ...)`, -30 degrees in Blender XY, between the ocean
edges 0 and 1), a along the coast toward edge 5 (+60 degrees); the beach edges 2 and 5 lie at
a = -/+ APOTHEM for s in [-8, 8].

- Made ground: a flagged apron at QT from s = -3 to the quay face at s = QS (water about 1.1 m deep
  there), and a turf bank from QT down to just under the base's grass at s = -8.3, so the base's sand
  never shows through; return walls at a = +-A_END, 0.56 m inside the beach edges, so the neighbour's
  sand meets the base's.
- Quay: a straight granite face at s = QS along the coast, broken by the slipway and the breakwater's
  root; mooring rings under the coping, iron bollards along the edge.
- Breakwater: an arc about (QS, AC) of centreline radius RB from the quay round to THETA_END, a
  walkway at QT with an outer parapet to PT, and a round head; the basin inside holds a timber jetty
  on tarred piles and a flight of steps down the quay face. The entrance opens toward edge 2.
- Slipway: setts from the apron at s = SLIP_S0 down into the water past the quay, between dressed
  side walls.
- Stone: `_tunnel_portal`'s shared granite islands, built, baked and composed exactly as the approved
  rail viaduct does (`_rail_viaduct.islands`, `shared_bake`, `growth_maps`), so the harbour's granite
  is the viaduct's bake (same receiver signature, cached in target/rail_viaduct_bake). Walls take the
  foot band (damp and moss) on the course at the waterline: the weed-dark tide line of ref-1. Faces
  are flat-mapped cells merged by position and smoothed by angle, so the curved walls shade round.
"""
from __future__ import annotations

import json
import math
import os
import pathlib
import sys

import bmesh
import bpy
from mathutils import Vector

import _beach
import _rail_viaduct as rv
import _tunnel_portal as tp
from lib import bake, budgets, collider, export, geom, hexgeo, materials, scene

PIECE = "harbor"
APOTHEM = hexgeo.APOTHEM
WATER = -1.4
COS30, SIN30 = math.cos(math.radians(30)), 0.5
N = (COS30, -SIN30)  # seaward (Blender XY)
T = (SIN30, COS30)  # along the coast, toward edge 5

QS = 5.0  # the quay face (s): water 1.15 m deep at its foot
QT = 0.3  # apron, quay and walkway top (m over the tile)
APRON_S0 = -3.0  # the apron's landward edge; the turf bank runs from here down to BANK_S0
BANK_S0, BANK_S1 = -8.3, -8.0  # the bank meets the base grass (tucked under it) and clears the sand
BANK_TUCK, BANK_CLEAR = -0.03, 0.03
WALL_S0 = -7.8  # the return walls start where the bank reaches A_END
A_END = APOTHEM - 0.56  # the return walls, inside the beach edges
# Breakwater: centre (QS, AC) in (s, a), centreline radius RB, half width HW, from the quay (theta 0, +a)
# round to THETA_END (theta 90 degrees points seaward); parapet from R_PI out, top PT.
AC, RB, HW = -1.0, 6.2, 1.2
R_IN, R_OUT = RB - HW, RB + HW
R_PI = R_OUT - 0.55
PT = QT + 0.75
THETA_END = math.radians(130.0)
# Slipway: a in [SLIP_A0, SLIP_A1], from s = SLIP_S0 at QT down to SLIP_S1 at SLIP_Y1.
SLIP_A0, SLIP_A1, SLIP_S0, SLIP_S1, SLIP_Y1 = -12.6, -9.4, -1.0, 7.5, -2.5
# Jetty: a in [-JW, JW], from the quay face to J_END, deck top JT.
JW, J_END, JT = 0.9, 8.5, 0.02
# Steps: down the quay face inside the basin from STEP_A0 toward -a, STEP_D deep, STEP_N treads.
STEP_A0, STEP_RUN, STEP_D, STEP_N = -2.5, 0.55, 1.0, 6
BURY = 0.3
Z_QUAY = -2.9  # quay face foot: under the bed at QS (-2.55) by the bury
Z_BREAK = -4.3  # breakwater foot: under the ocean floor
BOLLARDS = [("quay", -7.5), ("quay", -1.6), ("quay", 1.9), ("quay", 8.0), ("quay", 12.0),
            ("break", math.radians(52.0)), ("break", math.radians(98.0))]
RINGS = [-8.4, 2.6, 8.9]  # a of the mooring rings on the quay face
SLOTS = ("stone", "turf", "timber", "post", "iron", "rust")
COLOURS = {"timber": ((0.30, 0.255, 0.20), 0.85), "post": ((0.05, 0.042, 0.035), 0.8),
           "iron": ((0.035, 0.035, 0.038), 0.5), "rust": ((0.20, 0.075, 0.03), 0.7)}
# Per LOD: arc segment (m on the centreline), map scale of the stone cells, bollard sides, ring
# segments (0: none), separate planks, bank rows and columns.
LOD = [
    {"seg": 0.6, "sc": 1.0, "boll": 10, "ring": 8, "planks": True, "bank_s": 7, "bank_a": 11, "head": 10},
    {"seg": 1.3, "sc": 2.0, "boll": 6, "ring": 4, "planks": False, "bank_s": 4, "bank_a": 6, "head": 6},
    {"seg": 2.6, "sc": 4.0, "boll": 4, "ring": 0, "planks": False, "bank_s": 3, "bank_a": 3, "head": 4},
]
SHARP_DEG = 40.0


def pt(s, a, z):
    return (s * N[0] + a * T[0], s * N[1] + a * T[1], z)


def vec(ds, da, dz=0.0):
    return (ds * N[0] + da * T[0], ds * N[1] + da * T[1], dz)


def bed(s):
    return _beach.height(s)


def arc_sa(r, th):
    return QS + r * math.sin(th), AC + r * math.cos(th)


def radial(th):
    return vec(math.sin(th), math.cos(th))


def tangent(th):
    return vec(math.cos(th), -math.sin(th))


def bank_rows(n):
    """The turf bank's s rows: BANK_S0, BANK_S1, then n - 2 steps to APRON_S0."""
    return [BANK_S0, BANK_S1, WALL_S0] + [WALL_S0 + (APRON_S0 - WALL_S0) * i / (n - 2) for i in range(1, n - 1)]


def bank_y(s):
    if s <= BANK_S1:
        return BANK_TUCK + (BANK_CLEAR - BANK_TUCK) * (s - BANK_S0) / (BANK_S1 - BANK_S0)
    t = min(max((s - BANK_S1) / (APRON_S0 - BANK_S1), 0.0), 1.0)
    return BANK_CLEAR + (QT - BANK_CLEAR) * t * t * (3.0 - 2.0 * t)


def bank_half(s):
    """The bank's half extent along a at s: A_END, or 0.4 m inside the grass edges 3 and 4 (whose
    inward distance is APOTHEM + COS30 s - |a| / 2)."""
    return min(A_END, 2.0 * (APOTHEM - 0.4 + COS30 * s))


def bank_lin(s, rows):
    """The bank's height as its LOD's mesh draws it (linear between its rows)."""
    if s >= APRON_S0:
        return QT
    for s0, s1 in zip(rows, rows[1:]):
        if s0 - 1e-9 <= s <= s1 + 1e-9:
            t = (s - s0) / (s1 - s0)
            return bank_y(s0) + (bank_y(s1) - bank_y(s0)) * t
    return bank_y(rows[0])


def ramp_y(s):
    return QT + (SLIP_Y1 - QT) * (s - SLIP_S0) / (SLIP_S1 - SLIP_S0)


# ---------------------------------------------------------------------------------------------
# Stone faces: cells of the shared islands, rows anchored at the face's top.
def wall_rows(z_lo, top, sc):
    """Rows (z0, z1, island, v origin) from z_lo to top. At true scale: the top band under the top,
    the foot band on the course holding the waterline's damp (WATER + 0.2) when the face reaches it,
    panel rows of PH between and below. Coarser: panel rows of PH x sc down from the top."""
    ch, ph = tp.CH, tp.PH
    rows = []
    if sc == 1.0:
        rows.append((top - ch, top, "band_top", top - ch))
        k = math.ceil((top - (WATER + 0.2)) / ch)
        zf = top - k * ch
        lo_panel = top - ch
        if k >= 2 and zf + ch > z_lo:
            rows.append((zf, zf + ch, "band_foot", zf))
            z = zf + ch
            while z < top - ch - 1e-9:
                rows.append((z, min(z + ph, top - ch), "panel", z))
                z += ph
            lo_panel = zf
        z = lo_panel
        while z > z_lo + 1e-9:
            rows.append((z - ph, z, "panel", z - ph))
            z -= ph
    else:
        p = ph * sc
        z = top
        while z > z_lo + 1e-9:
            rows.append((z - p, z, "panel", z - p))
            z -= p
    out = []
    for z0, z1, name, vo in rows:
        a, b = max(z0, z_lo), min(z1, top)
        if b > a + 1e-6:
            out.append((a, b, name, vo))
    return sorted(out)


def col_edges(u_lo, u_hi, nrows, sc):
    e = set()
    for ri in range(nrows):
        for c0, c1 in rv.columns(u_lo, u_hi, ri, sc):
            for c in (c0, c1):
                if u_lo + 1e-6 < c < u_hi - 1e-6:
                    e.add(round(c, 6))
    return e


def face(b, isl, P, splits, rows, sc, expect, top_fn=None, bot_fn=None, slot="stone"):
    """Quads of every (row, split interval) of a face: P(u, z) -> point, u along the face, cells of the
    row's island at scale sc (columns staggered per row as the viaduct's), cut to [bot_fn, top_fn]."""
    u_lo, u_hi = splits[0], splits[-1]
    n = 0
    for ri, (z0, z1, name, vo) in enumerate(rows):
        cols = rv.columns(u_lo, u_hi, ri, sc)
        for ua, ub in zip(splits, splits[1:]):
            m = (ua + ub) / 2
            c0 = next(c[0] for c in cols if c[0] - 1e-6 <= m <= c[1] + 1e-6)
            lo = [z0 if bot_fn is None else max(z0, bot_fn(u)) for u in (ua, ub)]
            hi = [z1 if top_fn is None else min(z1, top_fn(u)) for u in (ua, ub)]
            if hi[0] - lo[0] < 1e-4 and hi[1] - lo[1] < 1e-4:
                continue
            if hi[0] - lo[0] < 1e-4:
                pts = [(ua, lo[0]), (ub, lo[1]), (ub, hi[1])]
            elif hi[1] - lo[1] < 1e-4:
                pts = [(ua, lo[0]), (ub, lo[1]), (ua, hi[0])]
            else:
                pts = [(ua, lo[0]), (ub, lo[1]), (ub, hi[1]), (ua, hi[0])]
            uvs = [isl[name].uv((u - c0) / sc, (z - vo) / sc) for u, z in pts]
            b.face([P(u, z) for u, z in pts], uvs, slot, expect(m) if callable(expect) else expect)
            n += 1
    return n


def cap(b, isl, P, u_lo, u_hi, v_lo, v_hi, sc, expect, u_splits=(), v_splits=(), skip=None, name="panel"):
    """A flat (or ruled) surface in (u, v) mapped on island `name` at scale sc: rows of PH x sc from
    v_lo, each row's columns staggered, split at u_splits / v_splits, cells where skip(u, v) dropped."""
    ph = tp.PH * sc
    rows = []
    v = v_lo
    while v < v_hi - 1e-9:
        rows.append((v, min(v + ph, v_hi), v))
        v += ph
    for ri, (v0, v1, vo) in enumerate(rows):
        cols = rv.columns(u_lo, u_hi, ri, sc)
        us = sorted({u_lo, u_hi} | {c for cc in cols for c in cc if u_lo < c < u_hi}
                    | {u for u in u_splits if u_lo < u < u_hi})
        vs = sorted({v0, v1} | {x for x in v_splits if v0 < x < v1})
        for ua, ub in zip(us, us[1:]):
            m = (ua + ub) / 2
            c0 = next(c[0] for c in cols if c[0] - 1e-6 <= m <= c[1] + 1e-6)
            for va, vb in zip(vs, vs[1:]):
                if skip is not None and skip((ua + ub) / 2, (va + vb) / 2):
                    continue
                pts = [(ua, va), (ub, va), (ub, vb), (ua, vb)]
                b.face([P(u, vv) for u, vv in pts], [isl[name].uv((u - c0) / sc, (vv - vo) / sc) for u, vv in pts],
                       "stone", expect)


def box(b, park, slot, lo, hi, frame, skip=()):
    """An axis box in the (s, a, z) frame (lo, hi as (s, a, z)) with every face but `skip`."""
    (s0, a0, z0), (s1, a1, z1) = lo, hi
    c = {(i, j, k): pt((s0, s1)[i], (a0, a1)[j], (z0, z1)[k]) for i in (0, 1) for j in (0, 1) for k in (0, 1)}
    quads = {"top": ([(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)], (0, 0, 1)),
             "bottom": ([(0, 0, 0), (0, 1, 0), (1, 1, 0), (1, 0, 0)], (0, 0, -1)),
             "+s": ([(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)], vec(1, 0)),
             "-s": ([(0, 0, 0), (0, 0, 1), (0, 1, 1), (0, 1, 0)], vec(-1, 0)),
             "+a": ([(0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)], vec(0, 1)),
             "-a": ([(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)], vec(0, -1))}
    for key, (q, ex) in quads.items():
        if key in skip:
            continue
        b.face([c[k] for k in q], [park] * 4, slot, ex)


def lathe(b, park, slot, centre, profile, sides):
    """A closed lathe about the vertical through `centre` (Blender x, y, z): profile [(r, dz)] from the
    foot up, the last point on the axis."""
    cx, cy, cz = centre
    rings = []
    for r, dz in profile:
        rings.append([(cx + r * math.cos(2 * math.pi * k / sides), cy + r * math.sin(2 * math.pi * k / sides), cz + dz)
                      for k in range(sides)])
    for i in range(len(rings) - 1):
        lo, hi = rings[i], rings[i + 1]
        for k in range(sides):
            k1 = (k + 1) % sides
            if profile[i + 1][0] < 1e-9:
                b.face([lo[k], lo[k1], hi[k]], [park] * 3, slot)
            else:
                b.face([lo[k], lo[k1], hi[k1], hi[k]], [park] * 4, slot)


def torus(b, park, slot, centre, axis, u_dir, big, small, n_big, n_small):
    ax, ud = Vector(axis).normalized(), Vector(u_dir).normalized()
    vd = ax.cross(ud)
    c = Vector(centre)
    pts = []
    for i in range(n_big):
        t = 2 * math.pi * i / n_big
        d = ud * math.cos(t) + vd * math.sin(t)
        pts.append([c + d * (big + small * math.cos(2 * math.pi * j / n_small)) + ax * small * math.sin(2 * math.pi * j / n_small)
                    for j in range(n_small)])
    for i in range(n_big):
        for j in range(n_small):
            i1, j1 = (i + 1) % n_big, (j + 1) % n_small
            b.face([tuple(pts[i][j]), tuple(pts[i1][j]), tuple(pts[i1][j1]), tuple(pts[i][j1])], [park] * 4, slot)


# ---------------------------------------------------------------------------------------------
def build_lod(name, li, isl, mats):
    d = LOD[li]
    sc = d["sc"]
    b = tp.Builder(SLOTS)
    park = {"turf": isl["park_turf"].uv(0.5, 0.5), "timber": isl["park_turf"].uv(0.5, 0.5),
            "post": isl["park_turf"].uv(0.5, 0.5), "iron": isl["park_iron"].uv(0.5, 0.5),
            "rust": isl["park_iron"].uv(0.5, 0.5)}
    up = (0.0, 0.0, 1.0)

    # Apron: (u, v) = (a, s), cut by the slipway and stopping at the quay face.
    def slip_cut(a, s):
        return SLIP_A0 < a < SLIP_A1 and s > SLIP_S0

    cap(b, isl, lambda a, s: pt(s, a, QT), -A_END, A_END, APRON_S0, QS, sc, up,
        u_splits=(SLIP_A0, SLIP_A1), v_splits=(SLIP_S0,), skip=slip_cut)

    # Turf bank.
    rows_s = bank_rows(d["bank_s"])
    na = d["bank_a"]
    for s0, s1 in zip(rows_s, rows_s[1:]):
        e0, e1 = bank_half(s0), bank_half(s1)
        for i in range(na):
            f0, f1 = -1 + 2 * i / na, -1 + 2 * (i + 1) / na
            b.face([pt(s0, f0 * e0, bank_y(s0)), pt(s0, f1 * e0, bank_y(s0)), pt(s1, f1 * e1, bank_y(s1)),
                    pt(s1, f0 * e1, bank_y(s1))], [park["turf"]] * 4, "turf", up)

    # Return walls at a = -/+ A_END, from the base's surface to the bank or the apron.
    zr = wall_rows(Z_QUAY, QT, sc)
    s_splits = sorted({WALL_S0, QS} | {s for s in rows_s if WALL_S0 < s < QS}
                      | col_edges(WALL_S0, QS, len(zr), sc) | {APRON_S0})
    for side in (-1, 1):
        face(b, isl, lambda s, z, side=side: pt(s, side * A_END, z), s_splits, zr, sc, vec(0, side),
             top_fn=lambda s: bank_lin(s, rows_s), bot_fn=lambda s: bed(s) - BURY)

    # Quay face at s = QS, between the slipway and the breakwater's root.
    qr = wall_rows(Z_QUAY, QT, sc)
    root_lo, root_hi = AC + R_IN, AC + R_OUT
    for a_lo, a_hi in ((-A_END, SLIP_A0), (SLIP_A1, root_lo), (root_hi, A_END)):
        sp = sorted({a_lo, a_hi} | col_edges(a_lo, a_hi, len(qr), sc))
        face(b, isl, lambda a, z: pt(QS, a, z), sp, qr, sc, vec(1, 0))

    # Slipway: setts at half scale on the ramp, cut faces inland, side and end walls in the water.
    ramp_sc = 0.5 * sc
    cap(b, isl, lambda a, s: pt(s, a, ramp_y(s)), SLIP_A0, SLIP_A1, SLIP_S0, SLIP_S1, ramp_sc, up,
        v_splits=(QS,), name="panel")
    cut_rows = wall_rows(ramp_y(QS) - 0.01, QT, sc)
    sp_in = sorted({SLIP_S0, QS} | col_edges(SLIP_S0, QS, len(cut_rows), sc))
    for a_w, side in ((SLIP_A0, 1), (SLIP_A1, -1)):
        face(b, isl, lambda s, z, a_w=a_w: pt(s, a_w, z), sp_in, cut_rows, sc, vec(0, side), bot_fn=ramp_y)
    out_rows = wall_rows(bed(SLIP_S1) - BURY, ramp_y(QS), sc)
    sp_out = sorted({QS, SLIP_S1} | col_edges(QS, SLIP_S1, len(out_rows), sc))
    for a_w, side in ((SLIP_A0, -1), (SLIP_A1, 1)):
        face(b, isl, lambda s, z, a_w=a_w: pt(s, a_w, z), sp_out, out_rows, sc, vec(0, side),
             top_fn=ramp_y, bot_fn=lambda s: bed(s) - BURY)
    end_rows = wall_rows(bed(SLIP_S1) - BURY, SLIP_Y1, sc)
    sp_end = sorted({SLIP_A0, SLIP_A1} | col_edges(SLIP_A0, SLIP_A1, len(end_rows), sc))
    face(b, isl, lambda a, z: pt(SLIP_S1, a, z), sp_end, end_rows, sc, vec(1, 0))

    # Breakwater. One theta split list for every face (no T-junctions on the curves).
    inner_rows = wall_rows(Z_BREAK, QT, sc)
    outer_rows = wall_rows(Z_BREAK, PT, sc)
    par_rows = wall_rows(QT, PT, sc)
    th = {0.0, THETA_END}
    nseg = max(1, math.ceil(RB * THETA_END / d["seg"]))
    th |= {THETA_END * i / nseg for i in range(1, nseg)}
    for r, rows in ((R_IN, inner_rows), (R_OUT, outer_rows), (R_PI, par_rows)):
        th |= {round(u / r, 9) for u in col_edges(0.0, r * THETA_END, len(rows), sc)}
    walk_rows = math.ceil((R_PI - R_IN) / (tp.PH * sc)) + 1
    th |= {round(u / RB, 9) for u in col_edges(0.0, RB * THETA_END, walk_rows, sc)}
    th = sorted(th)
    for r, rows, top, sgn in ((R_IN, inner_rows, QT, -1), (R_OUT, outer_rows, PT, 1), (R_PI, par_rows, PT, -1)):
        def P(u, z, r=r):
            s, a = arc_sa(r, u / r)
            return pt(s, a, z)
        face(b, isl, P, [t * r for t in th], rows, sc, lambda u, r=r, sgn=sgn: tuple(sgn * x for x in radial(u / r)))

    def walk_pt(z):
        def P(u, v):
            s, a = arc_sa(R_IN + v, u / RB)
            return pt(s, a, z)
        return P

    th_u = [t * RB for t in th]
    cap(b, isl, walk_pt(QT), 0.0, RB * THETA_END, 0.0, R_PI - R_IN, sc, up, u_splits=th_u)
    def par_pt(u, v):
        s, a = arc_sa(R_PI + v, u / RB)
        return pt(s, a, PT)

    cap(b, isl, par_pt, 0.0, RB * THETA_END, 0.0, R_OUT - R_PI, sc, up, u_splits=th_u)
    # Parapet ends: at the root (facing inland) and at the head.
    for t_end, sgn in ((0.0, -1), (THETA_END, 1)):
        ex = tuple(sgn * x for x in tangent(t_end))
        pts = [(R_PI, QT), (R_OUT, QT), (R_OUT, PT), (R_PI, PT)]
        b.face([pt(*arc_sa(r, t_end), z) for r, z in pts],
               [isl["band_top"].uv(r - R_PI, (z - QT) * 0.6) for r, z in pts], "stone", ex)
    # Head: a half round of radius HW beyond THETA_END, walls and a fan top.
    es, ea = arc_sa(RB, THETA_END)
    rd, tg = radial(THETA_END), tangent(THETA_END)
    nh = d["head"]
    phis = [math.pi * i / nh for i in range(nh + 1)]

    def head_xy(phi, r=HW):
        dx = rd[0] * math.cos(phi) + tg[0] * math.sin(phi)
        dy = rd[1] * math.cos(phi) + tg[1] * math.sin(phi)
        c = pt(es, ea, 0.0)
        return c[0] + r * dx, c[1] + r * dy

    hrows = wall_rows(Z_BREAK, QT, sc)
    h_splits = sorted({HW * p for p in phis} | col_edges(0.0, HW * math.pi, len(hrows), sc))
    face(b, isl, lambda u, z: (*head_xy(u / HW), z), h_splits, hrows, sc,
         lambda u: (rd[0] * math.cos(u / HW) + tg[0] * math.sin(u / HW), rd[1] * math.cos(u / HW) + tg[1] * math.sin(u / HW), 0.0))
    centre = pt(es, ea, QT)
    hp = [(*head_xy(u / HW), QT) for u in h_splits]
    for p0, p1 in zip(hp, hp[1:]):
        uvs = [isl["panel"].uv(0.7 + (q[0] - centre[0]) / sc, 0.7 + (q[1] - centre[1]) / sc) for q in (centre, p0, p1)]
        b.face([centre, p0, p1], uvs, "stone", up)

    # Steps down the quay face inside the basin (toward -a), each a stone block from the foot.
    for i in range(STEP_N):
        a1 = STEP_A0 - i * STEP_RUN
        a0 = a1 - STEP_RUN
        z1 = QT - (i + 1) * (QT - WATER) / STEP_N
        srows = wall_rows(Z_QUAY, z1, sc)
        face(b, isl, lambda a, z: pt(QS + STEP_D, a, z), sorted({a0, a1}), srows, sc, vec(1, 0))
        face(b, isl, lambda s, z, a0=a0: pt(s, a0, z), [QS, QS + STEP_D], srows, sc, vec(0, -1))
        if i == 0:
            face(b, isl, lambda s, z, a1=a1: pt(s, a1, z), [QS, QS + STEP_D], srows, sc, vec(0, 1))
        cap(b, isl, lambda a, s, z1=z1: pt(s, a, z1), a0, a1, QS, QS + STEP_D, sc, up)

    # Jetty: tarred piles, two stringers, planks across (LOD0) or a deck slab.
    posts = [QS + 0.6, QS + 2.2, J_END - 0.15]
    for k, s in enumerate(posts):
        for a in (-JW + 0.12, JW - 0.12):
            top = JT + (0.5 if k == len(posts) - 1 else -0.06)
            box(b, park["post"], "post", (s - 0.1, a - 0.1, bed(s) - BURY), (s + 0.1, a + 0.1, top), None,
                skip=("bottom",))
    for a in (-JW + 0.12, JW - 0.12):
        box(b, park["timber"], "timber", (QS, a - 0.07, JT - 0.26), (J_END, a + 0.07, JT - 0.06), None,
            skip=("bottom", "-s"))
    if d["planks"]:
        s = QS + 0.01
        while s + 0.2 <= J_END + 1e-6:
            box(b, park["timber"], "timber", (s, -JW - 0.04, JT - 0.06), (s + 0.2, JW + 0.04, JT), None, skip=("bottom",))
            s += 0.225
    else:
        box(b, park["timber"], "timber", (QS + 0.01, -JW - 0.04, JT - 0.06), (J_END, JW + 0.04, JT), None,
            skip=("bottom",))

    # Bollards on the quay edge and the walkway.
    prof = [(0.17, -0.05), (0.15, 0.08), (0.12, 0.32), (0.18, 0.40), (0.17, 0.47), (0.09, 0.53), (0.0, 0.55)]
    if d["boll"] <= 6:
        prof = [(0.17, -0.05), (0.12, 0.32), (0.18, 0.42), (0.0, 0.53)]
    for kind, v in BOLLARDS:
        if kind == "quay":
            c = pt(QS - 0.55, v, QT)
        else:
            c = pt(*arc_sa(R_IN + 0.5, v), QT)
        lathe(b, park["iron"], "iron", c, prof, d["boll"])
    # Mooring rings under the coping, flat on the face.
    if d["ring"]:
        for a in RINGS:
            c = pt(QS + 0.03, a, QT - 0.42)
            torus(b, park["rust"], "rust", c, vec(1, 0), (0.0, 0.0, 1.0), 0.13, 0.022, d["ring"], 4)
            box(b, park["rust"], "rust", (QS - 0.02, a - 0.035, QT - 0.32), (QS + 0.05, a + 0.035, QT - 0.25), None,
                skip=("-s",))
    return finish(b, name, mats)


def finish(b, name, mats):
    """Triangulate, merge coincident corners (UVs stay per loop), shade smooth with sharp edges by angle."""
    bmesh.ops.triangulate(b.bm, faces=b.bm.faces)
    bmesh.ops.remove_doubles(b.bm, verts=list(b.bm.verts), dist=1e-5)
    me = bpy.data.meshes.new(name)
    b.bm.to_mesh(me)
    b.bm.free()
    o = scene.link(bpy.data.objects.new(name, me))
    for m in mats:
        o.data.materials.append(m)
    for p in o.data.polygons:
        p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(SHARP_DEG))
    return o


def inside_errors(o):
    errs = []
    for v in o.data.vertices:
        if hexgeo.dist_to_border(v.co.x, v.co.y) < 0.3:
            errs.append(f"{o.name}: vertex {tuple(round(c, 3) for c in v.co)} within 0.3 m of the border")
            break
    return errs


def build_piece(generator):
    piece = PIECE
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    out.mkdir(parents=True, exist_ok=True)
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    isl = rv.islands()
    signature, baked, stats = rv.shared_bake(piece, isl, out)
    if stats:
        print(f"{piece}: bake stats {json.dumps(stats)}")
    alb, nrm, orm, msk = tp.compose_maps(isl, baked, {"piece": piece})
    rv.growth_maps(alb, nrm, orm, msk, isl)
    bake.write_png(tp.ATLAS, alb.reshape(-1, 4), str(out / f"{piece}.albedo.png"), non_color=False)
    bake.write_png(tp.NORMAL_SIZE, tp._down(nrm, tp.ATLAS, tp.NORMAL_SIZE, renormal=True), str(out / f"{piece}.normal.png"))
    bake.write_png(tp.ORM_SIZE, tp._down(orm, tp.ATLAS, tp.ORM_SIZE), str(out / f"{piece}.orm.png"))
    bake.write_png(tp.MASK_SIZE, tp._down(msk, tp.ATLAS, tp.MASK_SIZE), str(out / f"{piece}.masks.png"))

    mats = [materials.pbr_material(f"{piece}_stone", (0.30, 0.29, 0.27, 1.0), 0.9),
            materials.pbr_material(f"{piece}_turf", (0.2, 0.3, 0.12, 1.0), 0.95)]
    mats += [materials.pbr_material(f"{piece}_{k}", (*COLOURS[k][0], 1.0), COLOURS[k][1]) for k in SLOTS[2:]]
    root = scene.empty(piece)
    lods, errs = [], []
    density = None
    for li in range(3):
        o = build_lod(f"{piece}_lod{li}", li, isl, mats)
        errs += inside_errors(o)
        if li == 0:
            density = tp.slot_density(o, 0)
        o.parent = root
        lods.append(o)
    tris = [geom.tri_count(o) for o in lods]
    depth = {s: round(WATER - bed(s), 3) for s in (QS, QS + 1.0, J_END, QS + R_IN, QS + RB, SLIP_S1)}
    print(f"{piece}: tris per LOD {tris}, stone density {density}, water depth by s {depth}")
    assert not errs, "\n".join(errs)
    budgets.check(tris, "hero", piece)
    assert density["median"] >= 256.0, density
    slots = [sorted({o.data.materials[p.material_index].name for p in o.data.polygons}) for o in lods]
    print(f"{piece}: slots per LOD {slots}")

    col = collider.collider_from(lods[2], "box", f"{piece}_collider")
    col.parent = root
    export.add_socket("anchor-prop-0", pt(J_END + 0.6, 0.0, WATER), root, -30.0, kind="mooring")
    export.add_socket("anchor-prop-1", pt(QS + 1.6, -6.8, WATER), root, 60.0, kind="mooring")
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    rep_path = out / "export-report.json"
    rep = json.loads(rep_path.read_text())
    rep["pngFallbackSize"] = {"albedo": tp.PNG_ALBEDO}
    rep_path.write_text(json.dumps(rep, indent=2, sort_keys=True) + "\n")
    bake.write_bake_report(
        str(out / "bake-report.json"), receiverSignature=signature,
        device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=tp.SAMPLES, marginPx=tp.MARGIN,
        cageExtrusionM=tp.CAGE, maxRayDistanceM=tp.MAX_RAY, aoDistanceM=tp.AO_DIST,
        channels={"albedo": {"size": tp.ATLAS, "colorspace": "srgb"},
                  "normal": {"size": tp.NORMAL_SIZE, "colorspace": "linear"},
                  "orm": {"size": tp.ORM_SIZE, "colorspace": "linear"},
                  "masks": {"size": tp.MASK_SIZE, "colorspace": "linear"}},
        texelDensityPxPerM={"stone": density}, bakeStats=stats, lodTris=tris,
        lod2Drops={f"{piece}_rust": "mooring rings 0.3 m across: under a pixel at 400 m (0.31 m)"},
        islands={k: [v.x0, v.y0, v.pw, v.ph] for k, v in sorted(isl.items())},
        harbor={"quayS": QS, "quayTopM": QT, "breakwater": {"centreSA": [QS, AC], "radiusM": RB, "halfWidthM": HW,
                                                             "endDeg": math.degrees(THETA_END), "parapetTopM": PT},
                "slipway": {"a": [SLIP_A0, SLIP_A1], "s": [SLIP_S0, SLIP_S1], "endM": SLIP_Y1},
                "jetty": {"halfWidthM": JW, "endS": J_END, "deckM": JT}, "waterDepthByS": {str(k): v for k, v in depth.items()},
                "sharedBake": "the rail viaduct's bake (same islands, same receiver signature)"},
        skipped=skip_bake)
    print(json.dumps({"piece": piece, "tris": tris, "density": density}))
    return root, lods
