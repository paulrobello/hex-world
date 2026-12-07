"""Lighthouse family (P6 coast tile): the tower, its gravel yard and its low yard wall, with the lamp
head as a part the runtime turns. Owner-approved references: assets-source/refs/lighthouse
(ref-1 tower look, ref-2 lantern and gallery, ref-3 the night beam). The beam questions BQ10-BQ14
were never answered; this piece takes the recorded defaults (one wide red band over white, about 20 m
to the finial, a black iron gallery on stone corbels, a lantern of slender glazing bars round a
faceted lens, a black dome with a ball finial).

Frame: Blender (x, y, z) exports as runtime (x, z, -y). The pivot is the tower's centre at ground
level; the tower door faces +x, and so does the yard, which runs from the tower to the keeper's
cottage (`house_cottage_b`, placed by the tile 6.5 m out along +x, turned to face back, its front wall
at x = COTTAGE_FRONT_X). The wall rounds the back of the tower and runs straight to the cottage's
front corners, with a gate in its +y leg (runtime -z).

The lamp head: the part node `lighthouse_lamp_lod<n>` (`hex_render::lighthouse`, LAMP_PART) at the
lens centre (LENS_Z on the tower axis), unrotated, so its local +Y (Blender +Z) is the vertical lens
axis that `spin_lamps` turns it about, and its local +X is the beam axis the runtime's beam hangs
along. The lens is slot `lighthouse_lens_glass` (masks B = 1: the night hook lights it) with two
bullseye panels facing local +X and -X.

The lantern has no glass panes: kit materials are opaque, so a glazed lantern would hide the lens.
Its slender iron glazing bars show the lens between them (owner question LH-Q1).

Look: colour-only slots plus a unique 1024² masks atlas (R snow, G porosity, B night on the lens and
the tower windows, A baked AO), as on the windmill: a round tower and a dome take no world-space
tileable set. The yard floor samples the shared `gravel` set (house_pad's yard)."""
import math

import bmesh
import bpy
from mathutils import Vector

from lib import scene

P = "lighthouse"
DROP = -0.35  # walls and shafts start below the beach cap so nothing floats over a dip
SHARP_DEG = 50.0

# Tower shaft (z from 0): a round stone tower tapering from RB to RT, white with one wide red band.
RB, RT, H = 2.2, 1.6, 14.0
PLINTH_TOP = 0.55
RED = (6.2, 9.2)
# Gallery deck on stone corbels, its railing, the watch room, the lantern and the dome.
GAL_R, GAL_Z0, GAL_Z1 = 2.4, H, H + 0.28
RAIL_R, RAIL_H = 2.32, 1.0
WATCH_R, WATCH_Z1 = 1.25, H + 0.95
LANT_R, LANT_Z1 = 1.12, H + 2.9
EAVE_R, EAVE_Z1 = 1.34, LANT_Z1 + 0.22
DOME_H = 1.25
BALL_R = 0.26
FINIAL_TOP = 20.0
# The lens: a faceted drum on a pedestal, centred on the tower axis at LENS_Z.
LENS_Z = (WATCH_Z1 + LANT_Z1) / 2
LENS_R, LENS_HALF = 0.55, 0.62
PEDESTAL_R = 0.3

# Yard: gravel floor (a disc round the tower and a rectangle out to the cottage front) and its wall.
YARD_R = 3.1
YARD_TOP = 0.04
COTTAGE_AT_X = 6.5  # where the tile places house_cottage_b (yaw turned to face the tower)
COTTAGE_FRONT_X = COTTAGE_AT_X - 2.2  # house_cottage_b's front wall (Blender x = 2.2 in its frame)
COTTAGE_HALF_W = 3.2
WALL_R, WALL_Y, WALL_T, WALL_H = 3.0, 3.0, 0.22, 0.9
GATE = (1.5, 2.7)  # the gate's x range in the +y leg

# Tower door (+x) and windows: (azimuth deg, sill z, width, height).
DOOR_W, DOOR_H = 0.9, 2.05
WINDOWS = [(55.0, 3.6, 0.45, 0.6), (200.0, 4.4, 0.45, 0.6), (120.0, 10.4, 0.42, 0.55),
           (300.0, 11.6, 0.42, 0.55), (10.0, 12.4, 0.42, 0.55)]

# Linear colours; the manifest carries the same values (every slot but the gravel is colour-only).
SLOTS = {
    "white": ((0.80, 0.79, 0.75), 0.85, (1.0, 0.45, 0.0)),
    "red": ((0.42, 0.035, 0.03), 0.75, (1.0, 0.4, 0.0)),
    "stone": ((0.40, 0.39, 0.36), 0.9, (1.0, 0.5, 0.0)),
    "iron": ((0.03, 0.03, 0.032), 0.5, (1.0, 0.15, 0.0)),
    "door": ((0.10, 0.17, 0.11), 0.7, (1.0, 0.5, 0.0)),
    "glass": ((0.20, 0.16, 0.10), 0.2, (0.0, 0.05, 1.0)),
    "lens_glass": ((0.55, 0.47, 0.30), 0.1, (0.0, 0.05, 1.0)),
    "gravel": ((0.72, 0.70, 0.66), 1.0, (1.0, 0.6, 0.0)),
}
NAMES = [f"{P}_{s}" for s in SLOTS]

# seg: the shaft; top_seg: the gallery deck, watch room, lantern eave and dome. posts 0 draws the
# railing as a double-sided band (LOD1, LOD2).
LOD = [
    {"seg": 20, "top_seg": 16, "corbels": 8, "posts": 12, "rail_seg": 12, "mid_rail": False, "bars": 10,
     "bands": 1, "dome": 3, "ball": (6, 4), "frames": True, "yard_seg": 20, "wall_seg": 10, "lens_seg": 8,
     "bulls": True},
    {"seg": 12, "top_seg": 10, "corbels": 0, "posts": 0, "rail_seg": 10, "mid_rail": False, "bars": 6,
     "bands": 0, "dome": 2, "ball": (6, 2), "frames": False, "yard_seg": 12, "wall_seg": 5, "lens_seg": 6,
     "bulls": True},
    {"seg": 8, "corbels": 0, "posts": 0, "rail_seg": 0, "mid_rail": False, "bars": 0, "bands": 0,
     "dome": 1, "ball": None, "frames": False, "yard_seg": 8, "wall_seg": 2, "lens_seg": 4, "bulls": False},
]


def radius(z):
    return RB + (RT - RB) * z / H


class Mesh:
    """bmesh accumulator with per-face slot indices (parts never share vertices)."""

    def __init__(self):
        self.bm = bmesh.new()
        self.idx = {s: i for i, s in enumerate(SLOTS)}

    def face(self, pts, slot, expect=None):
        f = self.bm.faces.new([self.bm.verts.new(Vector(p)) for p in pts])
        f.material_index = self.idx[slot]
        if expect is not None:
            f.normal_update()
            if f.normal.dot(Vector(expect)) < 0:
                f.normal_flip()
        return f

    def ring(self, centre, r, seg, offset=0.5, axis="z"):
        out = []
        for k in range(seg):
            a = 2 * math.pi * (k + offset) / seg
            if axis == "z":
                out.append(Vector(centre) + Vector((r * math.cos(a), r * math.sin(a), 0.0)))
            else:
                out.append(Vector(centre) + Vector((0.0, r * math.cos(a), r * math.sin(a))))
        return out

    def lathe(self, profile, seg, slots, offset=0.5, axis="z", caps=(None, None)):
        """Surface of revolution: profile [(radius, h)] bottom to top, band i in slots[i]; axis "z"
        about Blender +Z, "x" about +X (h along x). caps: slot for a cap over the first/last ring."""
        rings = []
        for r, hh in profile:
            c = (0.0, 0.0, hh) if axis == "z" else (hh, 0.0, 0.0)
            rings.append(self.ring(c, r, seg, offset, axis))
        up = Vector((0, 0, 1)) if axis == "z" else Vector((1, 0, 0))
        for i in range(len(rings) - 1):
            # Outward normal of the profile step in the (radius, height) plane: (dh, -dr).
            dr, dh = profile[i + 1][0] - profile[i][0], profile[i + 1][1] - profile[i][1]
            for k in range(seg):
                j = (k + 1) % seg
                q = [rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]]
                mid = sum(q, Vector()) / 4
                radial = (mid - up * mid.dot(up)).normalized()
                self.face(q, slots[i], radial * dh - up * dr)
        if caps[0]:
            self.face(rings[0], caps[0], -up)
        if caps[1]:
            self.face(rings[-1], caps[1], up)
        return rings

    def bar(self, a, b, half, up, slot, caps=(False, False)):
        """Rectangular bar from a to b, half sizes (across, along `up`)."""
        a, b = Vector(a), Vector(b)
        t = (b - a).normalized()
        n1 = (Vector(up) - t * Vector(up).dot(t)).normalized()
        n2 = t.cross(n1)
        corners = [(1, 1), (-1, 1), (-1, -1), (1, -1)]
        ra = [a + n2 * sw * half[0] + n1 * sh * half[1] for sw, sh in corners]
        rb = [b + n2 * sw * half[0] + n1 * sh * half[1] for sw, sh in corners]
        for i in range(4):
            j = (i + 1) % 4
            mid = (ra[i] + ra[j] + rb[i] + rb[j]) / 4
            axis = a + t * (mid - a).dot(t)
            self.face([ra[i], ra[j], rb[j], rb[i]], slot, mid - axis)
        if caps[0]:
            self.face(ra, slot, -t)
        if caps[1]:
            self.face(rb, slot, t)

    def hoop(self, z, r, half, seg, slot):
        """A square-section ring (a rail) of radius r at height z."""
        pts = self.ring((0, 0, z), r, seg, 0.0)
        for k in range(seg):
            a, b = pts[k], pts[(k + 1) % seg]
            ext = (b - a).normalized() * half[0]
            self.bar(a - ext, b + ext, half, (0, 0, 1), slot)

    def obj(self, name, location=(0.0, 0.0, 0.0), rotation=(0.0, 0.0, 0.0)):
        bmesh.ops.triangulate(self.bm, faces=self.bm.faces)
        for f in self.bm.faces:
            f.smooth = True
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        mesh.set_sharp_from_angle(angle=math.radians(SHARP_DEG))
        o = scene.link(bpy.data.objects.new(name, mesh))
        o.location = location
        o.rotation_euler = rotation
        for s in SLOTS:
            o.data.materials.append(bpy.data.materials[f"{P}_{s}"])
        return o


def facet(az_deg, z, seg, proud=0.0):
    """Point on the shaft facet centred at az_deg, with its tangent t, up-slope u and normal n."""
    a = math.radians(az_deg)
    alpha = math.atan((RB - RT) / H)
    r = radius(z) * math.cos(math.pi / seg)
    radial = Vector((math.cos(a), math.sin(a), 0.0))
    n = (radial * math.cos(alpha) + Vector((0, 0, 1)) * math.sin(alpha)).normalized()
    t = Vector((-math.sin(a), math.cos(a), 0.0))
    u = n.cross(t).normalized()
    return radial * r + Vector((0, 0, z)) + n * proud, t, u, n


def window(m, az, z0, w, h, frames, seg):
    """Glass on a shaft facet (facets are centred on (k + 0.5) * 360 / seg, so az snaps to one), with a
    stone surround proud of it at LOD0."""
    step = 360.0 / seg
    az = (round(az / step - 0.5) + 0.5) * step
    c, t, u, n = facet(az, z0 + h / 2, seg)

    def q(du, dv, out):
        return c + t * du + u * dv + n * out

    hw, hh = w / 2, h / 2
    m.face([q(-hw, -hh, 0.012), q(hw, -hh, 0.012), q(hw, hh, 0.012), q(-hw, hh, 0.012)], "glass", n)
    if not frames:
        return
    f, p = 0.08, 0.06
    outer = [(-hw - f, -hh - f), (hw + f, -hh - f), (hw + f, hh + f), (-hw - f, hh + f)]
    inner = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
    for i in range(4):
        j = (i + 1) % 4
        (ou0, ov0), (ou1, ov1) = outer[i], outer[j]
        (iu0, iv0), (iu1, iv1) = inner[i], inner[j]
        m.face([q(ou0, ov0, p), q(ou1, ov1, p), q(iu1, iv1, p), q(iu0, iv0, p)], "stone", n)
        side = (t * ((ou0 + ou1) / 2) + u * ((ov0 + ov1) / 2)).normalized()
        m.face([q(iu0, iv0, p), q(iu1, iv1, p), q(iu1, iv1, 0.012), q(iu0, iv0, 0.012)], "stone", -side)


def door(m, frames, seg):
    """The plank door on the +x facet (the shaft's facets are centred on half steps, so the door sits
    on the facet nearest +x), under a stone lintel and jambs."""
    az = 0.5 * 360.0 / seg if seg % 2 else 0.0
    c, t, u, n = facet(az, 0.0, seg)

    def q(du, z, out):
        return c + t * du + u * (z / u.z) + n * out

    hw = DOOR_W / 2
    m.face([q(-hw, YARD_TOP, 0.03), q(hw, YARD_TOP, 0.03), q(hw, DOOR_H, 0.03), q(-hw, DOOR_H, 0.03)], "door", n)
    if frames:
        jamb = (0.09, 0.07)
        for s in (-1, 1):
            m.bar(q(s * (hw + 0.09), YARD_TOP, 0.07), q(s * (hw + 0.09), DOOR_H, 0.07), jamb, n, "stone")
        lintel = q(0.0, DOOR_H + 0.1, 0.07)
        m.bar(lintel - t * (hw + 0.2), lintel + t * (hw + 0.2), (0.1, 0.07), n, "stone", caps=(True, True))


def shaft(m, lod):
    seg = lod["seg"]
    prof = [(radius(DROP) + 0.12, DROP), (radius(PLINTH_TOP) + 0.12, PLINTH_TOP),
            (radius(PLINTH_TOP), PLINTH_TOP), (radius(RED[0]), RED[0]), (radius(RED[1]), RED[1]),
            (radius(H), H)]
    m.lathe(prof, seg, ["stone", "stone", "white", "red", "white"], offset=0.5)


def gallery(m, lod):
    seg = lod["top_seg"]
    # Deck: a thick iron disc under its own overhang, with a soffit.
    m.lathe([(radius(H) - 0.05, GAL_Z0 - 0.02), (GAL_R, GAL_Z0), (GAL_R, GAL_Z1), (WATCH_R, GAL_Z1)], seg,
            ["iron", "iron", "iron"], offset=0.5)
    # Stone corbels under the deck (ref-2).
    for k in range(lod["corbels"]):
        a = 2 * math.pi * (k + 0.5) / lod["corbels"]
        d = Vector((math.cos(a), math.sin(a), 0.0))
        r0 = radius(H - 0.9) - 0.05
        m.bar(d * r0 + Vector((0, 0, H - 0.45)), d * (GAL_R - 0.15) + Vector((0, 0, H - 0.45)),
              (0.13, 0.42), (0, 0, 1), "stone", caps=(False, True))
    # Railing: posts, a top rail and a mid rail.
    if lod["posts"]:
        m.hoop(GAL_Z1 + RAIL_H, RAIL_R, (0.035, 0.035), lod["rail_seg"], "iron")
        if lod["mid_rail"]:
            m.hoop(GAL_Z1 + RAIL_H * 0.5, RAIL_R, (0.02, 0.02), lod["rail_seg"], "iron")
        for k in range(lod["posts"]):
            a = 2 * math.pi * k / lod["posts"]
            d = Vector((math.cos(a), math.sin(a), 0.0)) * RAIL_R
            m.bar(d + Vector((0, 0, GAL_Z1)), d + Vector((0, 0, GAL_Z1 + RAIL_H)), (0.025, 0.025), (1, 0, 0), "iron")
    else:
        # The railing as one low iron band (double-sided).
        seg = lod["rail_seg"]
        ring_lo = m.ring((0, 0, GAL_Z1), RAIL_R, seg)
        for k in range(seg):
            j = (k + 1) % seg
            a, b = ring_lo[k], ring_lo[j]
            top = Vector((0, 0, RAIL_H * 0.8))
            out = (a + b) / 2
            out.z = 0
            m.face([a, b, b + top, a + top], "iron", out)
            m.face([a - out * 0.01, b - out * 0.01, b + top - out * 0.01, a + top - out * 0.01], "iron", -out)


def lantern(m, lod):
    seg = lod["top_seg"]
    # Watch room drum (iron), its roof is the lantern floor; the lens pedestal stands on it.
    m.lathe([(WATCH_R, GAL_Z1), (WATCH_R, WATCH_Z1), (0.0001, WATCH_Z1)], seg, ["iron", "iron"], offset=0.5)
    m.lathe([(PEDESTAL_R, WATCH_Z1), (PEDESTAL_R * 0.7, LENS_Z - LENS_HALF)], max(seg // 2, 4), ["iron"], offset=0.5)
    if lod["bars"]:
        for k in range(lod["bars"]):
            a = 2 * math.pi * (k + 0.5) / lod["bars"]
            d = Vector((math.cos(a), math.sin(a), 0.0)) * LANT_R
            m.bar(d + Vector((0, 0, WATCH_Z1)), d + Vector((0, 0, LANT_Z1)), (0.03, 0.03), d, "iron")
        for b in range(lod["bands"]):
            z = WATCH_Z1 + (LANT_Z1 - WATCH_Z1) * (b + 1) / (lod["bands"] + 1)
            m.hoop(z, LANT_R, (0.022, 0.022), lod["bars"], "iron")
    # Eave band and the lantern's ceiling (faces down, so the dome reads closed from the gallery).
    m.lathe([(LANT_R, LANT_Z1), (EAVE_R, LANT_Z1), (EAVE_R, EAVE_Z1)], seg, ["iron", "iron"], offset=0.5)
    m.face(m.ring((0, 0, LANT_Z1 - 0.005), LANT_R, seg), "iron", (0, 0, -1))
    if lod["bars"] == 0:
        # LOD2: the lens shows as a lit drum inside four corner posts.
        for k in range(4):
            a = 2 * math.pi * (k + 0.5) / 4
            d = Vector((math.cos(a), math.sin(a), 0.0)) * LANT_R
            m.bar(d + Vector((0, 0, WATCH_Z1)), d + Vector((0, 0, LANT_Z1)), (0.05, 0.05), d, "iron")


def dome(m, lod):
    seg = lod["top_seg"]
    n = lod["dome"]
    prof = [(EAVE_R - 0.06, EAVE_Z1)]
    for i in range(1, n + 1):
        phi = math.pi / 2 * i / (n + 1)
        prof.append(((EAVE_R - 0.06) * math.cos(phi), EAVE_Z1 + DOME_H * math.sin(phi)))
    prof.append((0.12, EAVE_Z1 + DOME_H))
    m.lathe(prof, seg, ["iron"] * (len(prof) - 1), offset=0.5, caps=(None, "iron"))
    base = EAVE_Z1 + DOME_H
    if lod["ball"]:
        us, vs = lod["ball"]
        c = Vector((0, 0, base + 0.12 + BALL_R))
        prof = [(1e-4, -BALL_R)] + [(BALL_R * math.sin(math.pi * i / vs), -BALL_R * math.cos(math.pi * i / vs))
                                    for i in range(1, vs)] + [(1e-4, BALL_R)]
        rings = [m.ring(c + Vector((0, 0, hh)), r, us) for r, hh in prof]
        for i in range(len(rings) - 1):
            for k in range(us):
                j = (k + 1) % us
                q = [rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]]
                m.face(q, "iron", sum(q, Vector()) / 4 - c)
        m.bar((0, 0, base), (0, 0, base + 0.14), (0.05, 0.05), (1, 0, 0), "iron")
        m.bar((0, 0, base + 0.1 + 2 * BALL_R), (0, 0, FINIAL_TOP), (0.018, 0.018), (1, 0, 0), "iron", caps=(False, True))
    else:
        m.bar((0, 0, base), (0, 0, base + 0.12 + 2 * BALL_R), (0.16, 0.16), (1, 0, 0), "iron", caps=(False, True))


def yard_outline(seg):
    """The gravel floor's outline (Blender x, y), counter-clockwise: the back half circle of YARD_R
    round the tower, then the rectangle out to the cottage front at y = +-YARD_R."""
    pts = [(YARD_R * math.cos(a), YARD_R * math.sin(a))
           for a in (math.pi / 2 + math.pi * k / seg for k in range(seg + 1))]
    return pts + [(COTTAGE_FRONT_X, -YARD_R), (COTTAGE_FRONT_X, YARD_R)]


def yard(m, lod):
    """A gravel slab: a flat top at YARD_TOP, a vertical edge down to DROP (under the beach cap)."""
    outline = yard_outline(lod["yard_seg"])
    top = [Vector((x, y, YARD_TOP)) for x, y in outline]
    m.face(top, "gravel", (0, 0, 1))
    for i in range(len(top)):
        a, b = top[i], top[(i + 1) % len(top)]
        if abs(a.x - COTTAGE_FRONT_X) < 1e-6 and abs(b.x - COTTAGE_FRONT_X) < 1e-6:
            continue  # under the cottage's front wall
        mid = (a + b) / 2
        m.face([a, b, Vector((b.x, b.y, DROP)), Vector((a.x, a.y, DROP))], "gravel", Vector((mid.x, mid.y, 0)))


def wall_runs(lod):
    """Centre-line runs of the yard wall: the back arc (polyline) and the straight legs, the +y leg
    split by the gate. Returns lists of (x, y) points."""
    seg = lod["wall_seg"]
    arc = [(WALL_R * math.cos(a), WALL_R * math.sin(a))
           for a in (math.pi / 2 + math.pi * k / seg for k in range(seg + 1))]
    # The arc ends at (0, +-WALL_R) = the legs' start (WALL_Y = WALL_R).
    end = COTTAGE_FRONT_X + 0.05
    return [arc, [(0.0, -WALL_Y), (end, -WALL_Y)], [(0.0, WALL_Y), (GATE[0], WALL_Y)],
            [(GATE[1], WALL_Y), (end, WALL_Y)]]


def wall(m, lod):
    """A white wall of WALL_T thickness, WALL_H above the yard, from DROP: two sides and a top along
    each run (mitred at polyline joints), with end caps only at the gate (the arc meets the legs, and
    the legs end inside the cottage's front wall)."""
    top_z = YARD_TOP + WALL_H
    capped = {(2, 1), (3, 0)}  # (run, end): the gate's two ends
    for r_i, run in enumerate(wall_runs(lod)):
        pts = [Vector((x, y, 0)) for x, y in run]
        n = len(pts)
        offs = []
        for i in range(n):
            d0 = (pts[i] - pts[i - 1]).normalized() if i > 0 else None
            d1 = (pts[i + 1] - pts[i]).normalized() if i < n - 1 else None
            d = ((d0 or d1) + (d1 or d0)).normalized()
            nrm = Vector((-d.y, d.x, 0))
            cosh = nrm.dot(Vector((-(d1 or d0).y, (d1 or d0).x, 0)))
            offs.append(nrm * (WALL_T / 2) / max(cosh, 0.5))
        for i in range(n - 1):
            a, b = pts[i], pts[i + 1]
            oa, ob = offs[i], offs[i + 1]
            out = Vector((-(b - a).y, (b - a).x, 0))
            z0, z1 = Vector((0, 0, DROP)), Vector((0, 0, top_z))
            m.face([a + oa + z0, b + ob + z0, b + ob + z1, a + oa + z1], "white", out)
            m.face([a - oa + z0, b - ob + z0, b - ob + z1, a - oa + z1], "white", -out)
            m.face([a + oa + z1, b + ob + z1, b - ob + z1, a - oa + z1], "white", (0, 0, 1))
        for i, s in ((0, -1), (n - 1, 1)):
            if (r_i, 0 if i == 0 else 1) not in capped:
                continue
            d = (pts[1] - pts[0]) if i == 0 else (pts[-1] - pts[-2])
            p, o = pts[i], offs[i]
            m.face([p + o + Vector((0, 0, DROP)), p - o + Vector((0, 0, DROP)), p - o + Vector((0, 0, top_z)),
                    p + o + Vector((0, 0, top_z))], "white", d * s)


def body_far():
    """LOD2 (from 400 m, where 0.31 m is about a pixel): a hexagonal shaft keeping the plinth, the red
    band and the windows, the deck, a one-sided railing band, the watch room, the eave and dome as one
    lathe, the finial as a post, the yard top and the wall as four runs without the gate."""
    m = Mesh()
    seg = 6
    m.lathe([(radius(DROP) + 0.12, DROP), (radius(PLINTH_TOP) + 0.12, PLINTH_TOP), (radius(RED[0]), RED[0]),
             (radius(RED[1]), RED[1]), (radius(H), H)], seg, ["stone", "white", "red", "white"], offset=0.5)
    door(m, False, seg)
    for az, z0, w, h in WINDOWS:
        window(m, az, z0, w, h, False, seg)
    m.lathe([(radius(H) - 0.05, GAL_Z0 - 0.02), (GAL_R, GAL_Z1), (WATCH_R, GAL_Z1)], seg, ["iron", "iron"], offset=0.5)
    ring = m.ring((0, 0, GAL_Z1), RAIL_R, seg)
    for k in range(seg):
        a, b = ring[k], ring[(k + 1) % seg]
        out = (a + b) / 2
        m.face([a, b, b + Vector((0, 0, RAIL_H * 0.8)), a + Vector((0, 0, RAIL_H * 0.8))], "iron", out)
    m.lathe([(WATCH_R, GAL_Z1), (WATCH_R, WATCH_Z1)], seg, ["iron"], offset=0.5, caps=(None, "iron"))
    m.lathe([(EAVE_R, LANT_Z1), (EAVE_R, EAVE_Z1), ((EAVE_R - 0.06) * 0.6, EAVE_Z1 + DOME_H * 0.8),
             (0.12, EAVE_Z1 + DOME_H)], seg, ["iron", "iron", "iron"], offset=0.5, caps=("iron", "iron"))
    m.bar((0, 0, EAVE_Z1 + DOME_H), (0, 0, FINIAL_TOP), (0.12, 0.12), (1, 0, 0), "iron", caps=(False, True))
    m.face([Vector((x, y, YARD_TOP)) for x, y in yard_outline(4)], "gravel", (0, 0, 1))
    top_z = YARD_TOP + WALL_H
    runs = [[(0.0, WALL_Y), (-WALL_R, WALL_Y * 0.0 + WALL_R * 0.55), (-WALL_R, -WALL_R * 0.55), (0.0, -WALL_Y)],
            [(0.0, -WALL_Y), (COTTAGE_FRONT_X + 0.05, -WALL_Y)], [(0.0, WALL_Y), (COTTAGE_FRONT_X + 0.05, WALL_Y)]]
    for run in runs:
        for a, b in zip(run, run[1:]):
            a, b = Vector((*a, 0.0)), Vector((*b, 0.0))
            n = Vector((-(b - a).y, (b - a).x, 0)).normalized() * (WALL_T / 2)
            z0, z1 = Vector((0, 0, DROP)), Vector((0, 0, top_z))
            m.face([a + n + z0, b + n + z0, b + n + z1, a + n + z1], "white", n)
            m.face([a - n + z0, b - n + z0, b - n + z1, a - n + z1], "white", -n)
            m.face([a + n + z1, b + n + z1, b - n + z1, a - n + z1], "white", (0, 0, 1))
    return m.obj(f"{P}_lod2")


def body(i):
    if i == 2:
        return body_far()
    lod = LOD[i]
    m = Mesh()
    shaft(m, lod)
    door(m, lod["frames"], lod["seg"])
    for az, z0, w, h in WINDOWS:
        window(m, az, z0, w, h, lod["frames"], lod["seg"])
    gallery(m, lod)
    lantern(m, lod)
    dome(m, lod)
    yard(m, lod)
    wall(m, lod)
    return m.obj(f"{P}_lod{i}")


def lamp(i):
    """The lamp head in its part node's frame: origin at the lens centre, the lens axis along local +Z
    (runtime +Y, the spin axis), a faceted drum of glass between iron collars, with a bullseye panel
    on +X and on -X (the beam axis)."""
    lod = LOD[i]
    seg = lod["lens_seg"]
    m = Mesh()
    r0, r1 = LENS_R * 0.78, LENS_R
    if i == 2:
        m.lathe([(r1, -LENS_HALF), (r1, LENS_HALF)], seg, ["lens_glass"], offset=0.5, caps=("iron", "iron"))
    else:
        m.lathe([(r0, -LENS_HALF), (r1, -LENS_HALF * 0.35), (r1, LENS_HALF * 0.35), (r0, LENS_HALF)], seg,
                ["lens_glass", "lens_glass", "lens_glass"], offset=0.5)
        m.lathe([(r0 + 0.04, -LENS_HALF - 0.08), (r0 + 0.04, -LENS_HALF + 0.02)], seg, ["iron"], offset=0.5,
                caps=("iron", None))
        m.lathe([(r0 + 0.04, LENS_HALF - 0.02), (r0 + 0.04, LENS_HALF + 0.08)], seg, ["iron"], offset=0.5,
                caps=(None, "iron"))
        if lod["bulls"]:
            # Each bullseye: an octagon a little proud of the drum's flat facet on +-X.
            apothem = r1 * math.cos(math.pi / seg)
            for s in (-1, 1):
                c = Vector((s * (apothem + 0.03), 0.0, 0.0))
                pts = [c + Vector((0.0, 0.28 * math.cos(2 * math.pi * k / 8), 0.28 * math.sin(2 * math.pi * k / 8)))
                       for k in range(8)]
                m.face(pts, "lens_glass", (s, 0, 0))
    o = m.obj(f"{P}_lamp_lod{i}", location=(0.0, 0.0, LENS_Z))
    o["kind"] = "lamp"
    return o
