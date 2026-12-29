"""Lighthouse family (P6 coast tile): the tower, its gravel yard and its low yard wall, with the lamp
head as a part the runtime turns. Owner-approved references: assets-source/refs/lighthouse
(ref-1 tower look, ref-2 lantern and gallery, ref-3 the night beam). The beam questions BQ10-BQ14
were never answered; this piece takes the recorded defaults (one wide red band over white, about 20 m
to the finial, a black iron gallery on stone corbels, a lantern of slender glazing bars round a
faceted lens, a black dome with a copper ball finial).

Frame: Blender (x, y, z) exports as runtime (x, z, -y). The pivot is the tower's centre at ground
level; the tower door faces +x, and so does the yard, which runs from the tower to the keeper's
cottage (`house_cottage_b`, placed by the tile 6.5 m out along +x, turned to face back, its front wall
at x = COTTAGE_FRONT_X). The wall rounds the back of the tower and runs straight to the cottage's
front corners, with a gate between two piers in its +y leg (runtime -z).

The lamp head: the part node `lighthouse_lamp_lod<n>` (`hex_render::lighthouse`, LAMP_PART) at the
lens centre (LENS_Z on the tower axis), unrotated, so its local +Y (Blender +Z) is the vertical lens
axis that `spin_lamps` turns it about, and its local +X is the beam axis the runtime's beam hangs
along. The lens is slot `lighthouse_lens_glass` (masks B = 1: the night hook lights it): a drum of
prism bands with a stepped bullseye panel facing local +X and -X.

The lantern has no glass panes: kit materials are opaque, so a glazed lantern would hide the lens.
Its slender iron glazing bars show the lens between them (owner question LH-Q1).

Shading: every surface of revolution (shaft, deck, watch room, eave, dome, rails, ball) shares its
ring vertices, so it shades as a smooth round surface; edges over SHARP_DEG (the deck lip, the plinth
ledge) stay crisp. Frames, corbels, bars and the lens facets keep their own vertices.

Look: colour-only slots plus a unique 1024² masks atlas (R snow, G porosity, B night on the lens and
the tower windows, A baked AO), as on the windmill: a round tower and a dome take no world-space
tileable set. The yard floor samples the shared `gravel` set (house_pad's yard)."""
import math

import bmesh
import bpy
from mathutils import Vector

import _tower_wall as tw
from lib import scene

P = "lighthouse"
DROP = -0.35  # walls and shafts start below the beach cap so nothing floats over a dip
SHARP_DEG = 50.0

# Tower shaft (z from 0): a round tower tapering from RB to RT, white with one wide red band, on a
# dark stone plinth PLINTH_OUT proud of it.
RB, RT, H = 2.2, 1.6, 14.0
PLINTH_TOP, PLINTH_OUT = 0.45, 0.22
SPLASH_Z = 2.1  # the ring where the stain at the shaft's foot (COLOR_0) has gone
RED = (6.2, 9.2)
# Gallery deck on stone corbels, its railing, the watch room, the lantern and the dome.
GAL_R, GAL_Z0, GAL_Z1 = 2.4, H, H + 0.28
CORBEL_H = 0.8
RAIL_R, RAIL_H = 2.32, 1.0
WATCH_R, WATCH_Z1 = 1.25, H + 0.95
LANT_R, LANT_Z1 = 1.12, H + 2.9
EAVE_R, EAVE_Z1 = 1.34, LANT_Z1 + 0.22
DOME_H = 1.25
BALL_R = 0.26
FINIAL_TOP = 20.0
# The lens: a faceted drum on a pedestal, centred on the tower axis at LENS_Z (15.925 m: the runtime
# lamp pin in walk::tests).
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
WALL_RIDGE = 0.05  # the coping's rounded crown over the wall top
GATE = (1.5, 2.7)  # the gate's x range in the +y leg
PIER = (0.3, 0.13, 1.15)  # gate pier: length along the wall, half width across, height
assert PIER[1] > WALL_T / 2 and PIER[2] > YARD_TOP + WALL_H + WALL_RIDGE, "a gate pier covers the wall end at the gate"

# Tower door (+x, recessed through the plinth) and windows: (azimuth deg, sill z, width, height).
DOOR_W, DOOR_H = 0.62, 2.0
WINDOWS = [(60.0, 3.4, 0.5, 0.78), (198.0, 7.3, 0.48, 0.74), (126.0, 10.4, 0.44, 0.7),
           (-36.0, 12.1, 0.42, 0.66)]

# Linear colours; the manifest carries the same values (`white` and `red` as `_tower_wall.tint` of them on the
# plaster set, `gravel` on its own set).
SLOTS = {
    "white": ((0.78, 0.77, 0.73), 0.85, (1.0, 0.45, 0.0)),
    "red": ((0.42, 0.035, 0.03), 0.75, (1.0, 0.4, 0.0)),
    "stone": ((0.46, 0.44, 0.40), 0.9, (1.0, 0.5, 0.0)),
    "plinth": ((0.09, 0.085, 0.08), 0.9, (1.0, 0.6, 0.0)),
    "iron": ((0.03, 0.03, 0.032), 0.5, (1.0, 0.15, 0.0)),
    "copper": ((0.36, 0.14, 0.07), 0.45, (1.0, 0.2, 0.0)),
    "door": ((0.10, 0.17, 0.11), 0.7, (1.0, 0.5, 0.0)),
    "glass": ((0.20, 0.16, 0.10), 0.2, (0.0, 0.05, 1.0)),
    "lens_glass": ((0.62, 0.66, 0.60), 0.1, (0.0, 0.05, 1.0)),
    "gravel": ((0.72, 0.70, 0.66), 1.0, (1.0, 0.6, 0.0)),
}
NAMES = [f"{P}_{s}" for s in SLOTS]

# seg: the shaft and plinth; top_seg: the deck, watch room, eave and dome; rail_seg: the gallery
# rails; posts 0 draws the railing as a double-sided band.
LOD = [
    {"seg": 18, "top_seg": 14, "corbels": 8, "posts": 12, "rail_seg": 12, "mid_rail": True, "bars": 10,
     "bands": 1, "dome": 2, "ball": (8, 3), "frames": True, "yard_seg": 10, "wall_seg": 6, "lens_seg": 6,
     "lens_bands": 8, "bulls": 2, "ladder": 4, "piers": True},
    {"seg": 12, "top_seg": 10, "corbels": 6, "posts": 0, "rail_seg": 10, "mid_rail": False, "bars": 6,
     "bands": 0, "dome": 2, "ball": (6, 2), "frames": False, "yard_seg": 8, "wall_seg": 4, "lens_seg": 6,
     "lens_bands": 3, "bulls": 1, "ladder": 0, "piers": True},
]


def radius(z):
    return RB + (RT - RB) * z / H


class Mesh:
    """bmesh accumulator with per-face slot indices. face() takes points (new vertices: a crisp part)
    or BMVerts (shared: a smooth surface)."""

    def __init__(self):
        self.bm = bmesh.new()
        self.idx = {s: i for i, s in enumerate(SLOTS)}

    def face(self, pts, slot, expect=None):
        vs = [p if isinstance(p, bmesh.types.BMVert) else self.bm.verts.new(Vector(p)) for p in pts]
        f = self.bm.faces.new(vs)
        f.material_index = self.idx[slot]
        if expect is not None:
            f.normal_update()
            if f.normal.dot(Vector(expect)) < 0:
                f.normal_flip()
        return f

    def ring(self, centre, r, seg, offset=0.5):
        return [Vector(centre) + Vector((r * math.cos(2 * math.pi * (k + offset) / seg),
                                         r * math.sin(2 * math.pi * (k + offset) / seg), 0.0)) for k in range(seg)]

    def lathe(self, profile, seg, slots, offset=0.5, caps=(None, None), smooth=True, skip=()):
        """Surface of revolution about Blender +Z: profile [(radius, z)] bottom to top, band i in
        slots[i], its outward side to the right of the profile's direction (so a profile running
        outward along the underside faces down). smooth shares the ring vertices; skip lists facet
        indices k (between ring vertices k and k+1) left open. caps: slot for a cap on the first/last
        ring."""
        rings = []
        for r, z in profile:
            pts = self.ring((0, 0, z), r, seg, offset)
            rings.append([self.bm.verts.new(p) for p in pts] if smooth else pts)
        up = Vector((0, 0, 1))
        for i in range(len(rings) - 1):
            dr, dz = profile[i + 1][0] - profile[i][0], profile[i + 1][1] - profile[i][1]
            for k in range(seg):
                if k in skip:
                    continue
                j = (k + 1) % seg
                q = [rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]]
                mid = sum(((v.co if smooth else v) for v in q), Vector()) / 4
                radial = Vector((mid.x, mid.y, 0.0)).normalized()
                self.face(q, slots[i], radial * dz - up * dr)
        for c, ring, sgn in ((caps[0], rings[0], -1), (caps[1], rings[-1], 1)):
            if c:
                self.face(ring if smooth else ring, c, up * sgn)
        return rings

    def bar(self, a, b, half, up, slot, caps=(False, False), sides=4, back=True):
        """A bar from a to b: rectangular (sides 4, half sizes across and along `up`) or triangular
        (sides 3, circumradius half[0]). back False leaves out the side away from `up`, against a wall."""
        a, b = Vector(a), Vector(b)
        t = (b - a).normalized()
        n1 = (Vector(up) - t * Vector(up).dot(t)).normalized()
        n2 = t.cross(n1)
        if sides == 4:
            corners = [(half[0], half[1]), (-half[0], half[1]), (-half[0], -half[1]), (half[0], -half[1])]
        else:
            corners = [(half[0] * math.cos(2 * math.pi * k / 3), half[0] * math.sin(2 * math.pi * k / 3)) for k in range(3)]
        ra = [a + n2 * u + n1 * v for u, v in corners]
        rb = [b + n2 * u + n1 * v for u, v in corners]
        for i in range(len(corners)):
            if not back and i == 2:
                continue
            j = (i + 1) % len(corners)
            mid = (ra[i] + ra[j] + rb[i] + rb[j]) / 4
            axis = a + t * (mid - a).dot(t)
            self.face([ra[i], ra[j], rb[j], rb[i]], slot, mid - axis)
        if caps[0]:
            self.face(ra, slot, -t)
        if caps[1]:
            self.face(rb, slot, t)

    def block(self, c, t, n, half_t, half_n, z0, z1, slot, top=False, bottom=True, back=False):
        """An axis-up box centred at c (z ignored) along tangent t and normal n."""
        c = Vector((c.x, c.y, 0.0))
        pts = {(st, sn, z): c + t * st * half_t + n * sn * half_n + Vector((0, 0, z))
               for st in (-1, 1) for sn in (-1, 1) for z in (z0, z1)}
        self.face([pts[(-1, 1, z0)], pts[(1, 1, z0)], pts[(1, 1, z1)], pts[(-1, 1, z1)]], slot, n)
        for st in (-1, 1):
            self.face([pts[(st, -1, z0)], pts[(st, 1, z0)], pts[(st, 1, z1)], pts[(st, -1, z1)]], slot, t * st)
        if back:
            self.face([pts[(-1, -1, z0)], pts[(1, -1, z0)], pts[(1, -1, z1)], pts[(-1, -1, z1)]], slot, -n)
        if bottom:
            self.face([pts[(-1, -1, z0)], pts[(1, -1, z0)], pts[(1, 1, z0)], pts[(-1, 1, z0)]], slot, (0, 0, -1))
        if top:
            self.face([pts[(-1, -1, z1)], pts[(1, -1, z1)], pts[(1, 1, z1)], pts[(-1, 1, z1)]], slot, (0, 0, 1))

    def obj(self, name, location=(0.0, 0.0, 0.0)):
        chart_walls(self)
        bmesh.ops.triangulate(self.bm, faces=self.bm.faces)
        for f in self.bm.faces:
            f.smooth = True
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        mesh.set_sharp_from_angle(angle=math.radians(SHARP_DEG))
        o = scene.link(bpy.data.objects.new(name, mesh))
        o.location = location
        for s in SLOTS:
            o.data.materials.append(bpy.data.materials[f"{P}_{s}"])
        return o


# The painted walls' charts on UV0 (`_tower_wall`): the shaft, and the yard wall's outer and inner sides unrolled
# along its run, the +y leg first.
SHAFT, WALL_OUT, WALL_IN = 1, 2, 3
WALL_LEG = COTTAGE_FRONT_X + 0.05
WALL_LEN, WALL_V = 2 * WALL_LEG + math.pi * WALL_R, YARD_TOP + WALL_H - DROP
PLACES = {SHAFT: (tw.PAD + tw.LEAD / tw.UV_M, tw.PAD), WALL_OUT: (tw.PAD + WALL_LEG / tw.UV_M, 0.443),
          WALL_IN: (tw.PAD + WALL_LEG / tw.UV_M, 0.497)}
RECTS = ((0.0, 0.555, 0.75, 1.0), (0.755, 0.0, 1.0, 1.0))


def chart_walls(m):
    """Puts the `white` and `red` faces of the shaft and the yard wall on their charts. The gate piers stay off them:
    their faces are smaller than the set's repeat."""
    tw.layers(m.bm)
    m.bm.faces.ensure_lookup_table()
    for f in m.bm.faces:
        if f.material_index not in (m.idx["white"], m.idx["red"]):
            continue
        c = f.calc_center_median()
        if math.hypot(c.x, c.y) < 2.45:
            tw.round_face(m.bm, f, SHAFT, RB, 0.0)
            continue
        if c.y > 2.8 and (abs(c.x - GATE[0] + PIER[0] / 2) <= PIER[0] / 2 + 1e-4
                          or abs(c.x - GATE[1] - PIER[0] / 2) <= PIER[0] / 2 + 1e-4):
            continue
        f.normal_update()
        arc = c.x < -1e-4
        out = Vector((c.x if arc else 0.0, c.y, 0.0)).normalized()
        outer, top = f.normal.dot(out) > -1e-3, f.normal.z > 0.5

        def to_uv(co, arc=arc, outer=outer, top=top, leg=math.copysign(1.0, c.y)):
            if arc:
                along, off = WALL_R * (math.atan2(co.y, co.x) % (2 * math.pi) - math.pi / 2), math.hypot(co.x, co.y)
            else:
                along, off = (-co.x if leg > 0 else math.pi * WALL_R + co.x), abs(co.y)
            across = (WALL_R - off if outer else off - WALL_R) + WALL_T / 2
            return along, WALL_V + max(across, 0.0) if top else min(co.z - DROP, WALL_V)
        tw.chart(m.bm, f, WALL_OUT if outer else WALL_IN, to_uv)


def stain_colour(co):
    """COLOR_0 of the painted walls: the shaft's as `grime_colour`, the yard wall's stained toward the ground."""
    if math.hypot(co.x, co.y) < 2.45:
        return tw.grime_colour(PLINTH_TOP, H, SPLASH_Z - PLINTH_TOP)(co)
    low = min(max(0.0, 1 - (co.z - DROP) / WALL_V), 1.0) * (0.75 + 0.25 * math.sin(2.3 * co.x + 1.1) * math.sin(1.7 * co.y))
    return tuple(1 - g * low for g in (0.42, 0.36, 0.48))


def weather(px, size):
    """Light weathering of the painted walls in masks A."""
    sills = [((az % 360.0) / 360.0, z, w / 2) for az, z, w, _h in WINDOWS]
    px, shaft = tw.weather(px, size, PLACES[SHAFT], tw.turns(RB) * tw.TILE_M, H, 0.0, PLINTH_TOP, sills)
    shares = [shaft]
    for i in (WALL_OUT, WALL_IN):
        px, share = tw.weather(px, size, PLACES[i], WALL_LEN, WALL_V + WALL_T, DROP, YARD_TOP, course=0.0,
                               run=(0.15, 0.5), splash=(0.1, 0.35), lead=WALL_LEG, seed=20 + i)
        shares.append(share)
    return px, shares


def facet(az_deg, z, seg, r_at=radius):
    """Point on the shaft facet centred at az_deg (facets are centred on multiples of 360/seg, between
    ring vertices at half steps), with its tangent t, up-slope u and outward normal n."""
    a = math.radians(az_deg)
    alpha = math.atan((RB - RT) / H)
    radial = Vector((math.cos(a), math.sin(a), 0.0))
    n = (radial * math.cos(alpha) + Vector((0, 0, 1)) * math.sin(alpha)).normalized()
    t = Vector((-math.sin(a), math.cos(a), 0.0))
    u = n.cross(t).normalized()
    return radial * r_at(z) * math.cos(math.pi / seg) + Vector((0, 0, z)), t, u, n


def snap(az, seg):
    step = 360.0 / seg
    return round(az / step) * step


def window(m, az, z0, w, h, frames, seg):
    """Glass on a shaft facet inside a stone frame proud of it (front ring, outer sides, inner
    reveal), a sill under it and a glazing bar, at LOD0; the glass alone otherwise."""
    c, t, u, n = facet(snap(az, seg), z0 + h / 2, seg)

    def q(du, dv, out):
        return c + t * du + u * dv + n * out

    hw, hh = w / 2, h / 2
    g = 0.012
    m.face([q(-hw, -hh, g), q(hw, -hh, g), q(hw, hh, g), q(-hw, hh, g)], "glass", n)
    if not frames:
        return
    f, p = 0.07, 0.07
    outer = [(-hw - f, -hh), (hw + f, -hh), (hw + f, hh + f), (-hw - f, hh + f)]
    inner = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
    for i in (1, 2, 3):  # the sides and the head; the sill makes the bottom
        j = (i + 1) % 4
        (ou0, ov0), (ou1, ov1) = outer[i], outer[j]
        (iu0, iv0), (iu1, iv1) = inner[i], inner[j]
        m.face([q(ou0, ov0, p), q(ou1, ov1, p), q(iu1, iv1, p), q(iu0, iv0, p)], "stone", n)
        side = (t * ((ou0 + ou1) / 2) + u * ((ov0 + ov1) / 2)).normalized()
        m.face([q(ou0, ov0, -0.03), q(ou1, ov1, -0.03), q(ou1, ov1, p), q(ou0, ov0, p)], "stone", side)
        m.face([q(iu0, iv0, p), q(iu1, iv1, p), q(iu1, iv1, g), q(iu0, iv0, g)], "stone", -side)
    # The sill: a slab under the opening, deeper than the frame, with its own drip edge.
    s0, s1 = -hh - 0.09, -hh
    corners = [q(-hw - f - 0.04, s0, -0.03), q(hw + f + 0.04, s0, -0.03), q(hw + f + 0.04, s0, 0.13),
               q(-hw - f - 0.04, s0, 0.13)]
    top = [v + u * (s1 - s0) for v in corners]
    m.face([corners[3], corners[2], top[2], top[3]], "stone", n)
    m.face([top[0], top[1], top[2], top[3]], "stone", u)
    m.face([corners[0], corners[1], corners[2], corners[3]], "stone", -u)
    for a_, b_, s in ((0, 3, -1), (1, 2, 1)):
        m.face([corners[a_], corners[b_], top[b_], top[a_]], "stone", t * s)
    m.face([q(-hw, -hh, g), q(hw, -hh, g), q(hw, -hh, 0.04), q(-hw, -hh, 0.04)], "stone", u)


def door(m, frames, seg):
    """The plank door on the +x facet, set back into the plinth's thickness (the plinth leaves the
    facet open below its top and lines the opening with reveals), with a stone surround on the shaft
    above: jambs, a lintel and a hood."""
    c, t, u, n = facet(0.0, 0.0, seg)
    half = radius(0.0) * math.sin(math.pi / seg) * 0.94
    hw = min(DOOR_W / 2, half - 0.03)

    def q(du, z, out):
        return c + t * du + u * (z / u.z) + n * out

    m.face([q(-hw, YARD_TOP, 0.02), q(hw, YARD_TOP, 0.02), q(hw, DOOR_H, 0.02), q(-hw, DOOR_H, 0.02)], "door", n)
    if frames:
        for s in (-1, 1):
            m.bar(q(s * (hw + 0.05), YARD_TOP, 0.04), q(s * (hw + 0.05), DOOR_H + 0.02, 0.04), (0.05, 0.08), n, "stone", back=False)
    lintel = q(0.0, DOOR_H + 0.11, 0.06)
    m.bar(lintel - t * (hw + 0.2), lintel + t * (hw + 0.2), (0.11, 0.1), n, "stone", caps=(True, True), back=False)
    if frames:
        hood = q(0.0, DOOR_H + 0.27, 0.1)
        m.bar(hood - t * (hw + 0.28), hood + t * (hw + 0.28), (0.05, 0.15), n, "stone", caps=(True, True), back=False)


def plinth_radius(z):
    return radius(z) + PLINTH_OUT


def plinth(m, seg, door_open):
    """The dark stone plinth: a vertical face and a level ledge back to the shaft. With door_open, facet
    0 (+x) is left open from the yard up and lined with two reveals and a threshold."""
    skip = (seg - 1,) if door_open else ()  # facet between vertices seg-1 and 0 is centred on +x
    m.lathe([(plinth_radius(DROP), DROP), (plinth_radius(PLINTH_TOP), PLINTH_TOP), (radius(PLINTH_TOP), PLINTH_TOP)],
            seg, ["plinth", "plinth"], skip=skip)
    if not door_open:
        return
    step = math.pi / seg
    for s in (-1, 1):
        d = Vector((math.cos(s * step), math.sin(s * step), 0.0))
        a0, a1 = d * radius(YARD_TOP), d * plinth_radius(YARD_TOP)
        b0, b1 = d * radius(PLINTH_TOP), d * plinth_radius(PLINTH_TOP)
        z0, z1 = Vector((0, 0, YARD_TOP)), Vector((0, 0, PLINTH_TOP))
        m.face([a0 + z0, a1 + z0, b1 + z1, b0 + z1], "plinth", Vector((0, -s, 0)))
    # The threshold: a stone step filling the opening's floor.
    z = Vector((0, 0, YARD_TOP + 0.02))
    d0 = Vector((math.cos(-step), math.sin(-step), 0.0))
    d1 = Vector((math.cos(step), math.sin(step), 0.0))
    r0, r1 = radius(YARD_TOP), plinth_radius(YARD_TOP)
    m.face([d0 * r0 + z, d1 * r0 + z, d1 * r1 + z, d0 * r1 + z], "plinth", (0, 0, 1))


def shaft(m, lod):
    seg = lod["seg"]
    plinth(m, seg, True)
    m.lathe([(radius(z), z) for z in (PLINTH_TOP, SPLASH_Z, *RED, H)], seg, ["white", "white", "red", "white"])


def corbel(m, a, lod0):
    """A stepped stone bracket under the deck: a deep upper block over a shallower lower block (one
    block at LOD1)."""
    d = Vector((math.cos(a), math.sin(a), 0.0))
    t = Vector((-d.y, d.x, 0.0))
    r0 = radius(H - CORBEL_H) - 0.06
    rout = GAL_R - 0.1
    if lod0:
        mid = r0 + (rout - r0) * 0.55
        upper_z = GAL_Z0 - CORBEL_H * 0.4
        m.block(d * ((r0 + rout) / 2), t, d, 0.13, (rout - r0) / 2, upper_z, GAL_Z0, "stone")
        m.block(d * ((r0 + mid) / 2), t, d, 0.11, (mid - r0) / 2, GAL_Z0 - CORBEL_H, upper_z, "stone")
    else:
        m.block(d * ((r0 + rout) / 2), t, d, 0.13, (rout - r0) / 2, GAL_Z0 - CORBEL_H * 0.6, GAL_Z0, "stone")


def gallery(m, lod):
    seg = lod["top_seg"]
    # Deck: a thick iron disc: soffit out from the shaft, the deck edge, the deck top in to the watch
    # room.
    m.lathe([(radius(H) - 0.05, GAL_Z0 - 0.02), (GAL_R, GAL_Z0), (GAL_R, GAL_Z1), (WATCH_R, GAL_Z1)], seg,
            ["iron", "iron", "iron"])
    for k in range(lod["corbels"]):
        corbel(m, 2 * math.pi * (k + 0.5) / lod["corbels"], lod["frames"])
    top = GAL_Z1 + RAIL_H
    rs = lod["rail_seg"]
    if lod["posts"]:
        # Top rail: a smooth hoop of triangular section (an outer face and a sloped top facing in).
        m.lathe([(RAIL_R + 0.03, top - 0.06), (RAIL_R + 0.03, top), (RAIL_R - 0.035, top - 0.03)], rs,
                ["iron", "iron"], offset=0.0)
        if lod["mid_rail"]:
            z = GAL_Z1 + RAIL_H * 0.45
            m.lathe([(RAIL_R + 0.015, z - 0.02), (RAIL_R + 0.015, z + 0.02)], rs, ["iron"], offset=0.0)
            m.lathe([(RAIL_R - 0.015, z + 0.02), (RAIL_R - 0.015, z - 0.02)], rs, ["iron"], offset=0.0)
        for k in range(lod["posts"]):
            a = 2 * math.pi * k / lod["posts"]
            d = Vector((math.cos(a), math.sin(a), 0.0)) * RAIL_R
            m.bar(d + Vector((0, 0, GAL_Z1)), d + Vector((0, 0, top - 0.05)), (0.03, 0.03), (1, 0, 0), "iron", sides=3)
    else:
        # The railing as one iron band, both faces.
        for r, rev in ((RAIL_R, False), (RAIL_R - 0.01, True)):
            prof = [(r, GAL_Z1), (r, GAL_Z1 + RAIL_H * 0.85)]
            m.lathe(prof[::-1] if rev else prof, rs, ["iron"], offset=0.0)


def lantern(m, lod):
    seg = lod["top_seg"]
    # Watch room drum (iron) capped by the lantern floor; the lens pedestal stands on it (its top is
    # under the lamp's lower collar).
    m.lathe([(WATCH_R, GAL_Z1), (WATCH_R, WATCH_Z1)], seg, ["iron"], caps=(None, "iron"))
    m.lathe([(PEDESTAL_R, WATCH_Z1), (PEDESTAL_R * 0.7, LENS_Z - LENS_HALF - 0.08)], 6, ["iron"])
    for k in range(lod["bars"]):
        a = 2 * math.pi * (k + 0.5) / lod["bars"]
        d = Vector((math.cos(a), math.sin(a), 0.0)) * LANT_R
        m.bar(d + Vector((0, 0, WATCH_Z1)), d + Vector((0, 0, LANT_Z1)), (0.035, 0.0), d, "iron", sides=3)
    for b in range(lod["bands"]):
        z = WATCH_Z1 + (LANT_Z1 - WATCH_Z1) * (b + 1) / (lod["bands"] + 1)
        bs = lod["bars"]
        m.lathe([(LANT_R + 0.02, z - 0.025), (LANT_R + 0.02, z + 0.025)], bs, ["iron"], offset=0.5, smooth=False)
        m.lathe([(LANT_R - 0.02, z + 0.025), (LANT_R - 0.02, z - 0.025)], bs, ["iron"], offset=0.5, smooth=False)
    # Lantern ceiling (faces down, so the dome reads closed from the gallery), the eave soffit and
    # band, a ledge, then the dome in one smooth lathe up to the finial collar.
    m.face(m.ring((0, 0, LANT_Z1 - 0.005), LANT_R, seg), "iron", (0, 0, -1))
    n = lod["dome"]
    prof = [(LANT_R, LANT_Z1), (EAVE_R, LANT_Z1), (EAVE_R, EAVE_Z1), (EAVE_R - 0.07, EAVE_Z1)]
    for i in range(1, n + 1):
        phi = math.pi / 2 * i / (n + 1)
        prof.append(((EAVE_R - 0.07) * math.cos(phi), EAVE_Z1 + DOME_H * math.sin(phi)))
    prof.append((0.14, EAVE_Z1 + DOME_H))
    prof.append((0.07, EAVE_Z1 + DOME_H + 0.1))
    m.lathe([(r, z) for r, z in prof], seg, ["iron"] * (len(prof) - 1))  # the ball sits on the collar
    base = EAVE_Z1 + DOME_H + 0.1
    if lod["ball"]:
        us, vs = lod["ball"]
        c = Vector((0, 0, base + BALL_R - 0.02))
        bm = m.bm
        top = bm.verts.new(c + Vector((0, 0, BALL_R)))
        bot = bm.verts.new(c - Vector((0, 0, BALL_R)))
        rings = []
        for i in range(1, vs):
            ring_c = c + Vector((0, 0, -BALL_R * math.cos(math.pi * i / vs)))
            rings.append([bm.verts.new(p) for p in m.ring(ring_c, BALL_R * math.sin(math.pi * i / vs), us, 0.0)])
        for k in range(us):
            j = (k + 1) % us
            m.face([bot, rings[0][j], rings[0][k]], "copper", rings[0][k].co - c)
            m.face([top, rings[-1][k], rings[-1][j]], "copper", rings[-1][k].co - c)
            for i in range(len(rings) - 1):
                q = [rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]]
                m.face(q, "copper", sum((v.co for v in q), Vector()) / 4 - c)
        m.bar((0, 0, base + 2 * BALL_R - 0.05), (0, 0, FINIAL_TOP), (0.02, 0.02), (1, 0, 0), "iron", caps=(False, True), sides=3)
    if lod["ladder"]:
        # The keeper's ladder from the gallery deck to the eave, on the lantern's land side.
        a = math.radians(160.0)
        d = Vector((math.cos(a), math.sin(a), 0.0))
        t = Vector((-d.y, d.x, 0.0))
        r = EAVE_R + 0.08
        for s in (-1, 1):
            p = d * r + t * s * 0.2
            m.bar(p + Vector((0, 0, GAL_Z1)), p + Vector((0, 0, EAVE_Z1 + 0.35)), (0.025, 0.025), d, "iron", sides=3)
        for i in range(lod["ladder"]):
            z = GAL_Z1 + 0.45 + i * (EAVE_Z1 - GAL_Z1 - 0.4) / lod["ladder"]
            m.bar(d * r + t * -0.2 + Vector((0, 0, z)), d * r + t * 0.2 + Vector((0, 0, z)), (0.018, 0.018), d,
                  "iron", sides=3)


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
        if mid.y < -YARD_R + 1e-6:
            continue  # inside the straight wall
        m.face([a, b, Vector((b.x, b.y, DROP)), Vector((a.x, a.y, DROP))], "gravel", Vector((mid.x, mid.y, 0)))


def wall_runs(seg):
    """Centre-line runs of the yard wall: the back arc (polyline) and the straight legs, the +y leg
    split by the gate. Returns lists of (x, y) points."""
    arc = [(WALL_R * math.cos(a), WALL_R * math.sin(a))
           for a in (math.pi / 2 + math.pi * k / seg for k in range(seg + 1))]
    end = COTTAGE_FRONT_X + 0.05
    return [arc, [(0.0, -WALL_Y), (end, -WALL_Y)], [(0.0, WALL_Y), (GATE[0], WALL_Y)],
            [(GATE[1], WALL_Y), (end, WALL_Y)]]


def wall(m, lod, ridge=True):
    """A white rendered wall of WALL_T thickness, WALL_H above the yard, from DROP, with a rounded
    coping (its crown WALL_RIDGE up); each run's faces share vertices, so the back arc shades round.
    The piers close the gate ends. A wall cap there would overlap the pier face."""
    top_z = YARD_TOP + WALL_H
    capped = set() if lod.get("piers") else {(2, 1), (3, 0)}
    for r_i, run in enumerate(wall_runs(lod["wall_seg"])):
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
        bm = m.bm
        lb = [bm.verts.new(p + o + Vector((0, 0, DROP))) for p, o in zip(pts, offs)]
        lt = [bm.verts.new(p + o + Vector((0, 0, top_z))) for p, o in zip(pts, offs)]
        rb = [bm.verts.new(p - o + Vector((0, 0, DROP))) for p, o in zip(pts, offs)]
        rt = [bm.verts.new(p - o + Vector((0, 0, top_z))) for p, o in zip(pts, offs)]
        crown = [bm.verts.new(p + Vector((0, 0, top_z + WALL_RIDGE))) for p in pts] if ridge else None
        for i in range(n - 1):
            out = Vector((-(pts[i + 1] - pts[i]).y, (pts[i + 1] - pts[i]).x, 0))
            m.face([lb[i], lb[i + 1], lt[i + 1], lt[i]], "white", out)
            m.face([rb[i], rb[i + 1], rt[i + 1], rt[i]], "white", -out)
            if ridge:
                m.face([lt[i], lt[i + 1], crown[i + 1], crown[i]], "white", out + Vector((0, 0, 1)) * out.length * 2)
                m.face([rt[i], rt[i + 1], crown[i + 1], crown[i]], "white", -out + Vector((0, 0, 1)) * out.length * 2)
            else:
                m.face([lt[i], lt[i + 1], rt[i + 1], rt[i]], "white", (0, 0, 1))
        for i, s in ((0, -1), (n - 1, 1)):
            if (r_i, 0 if i == 0 else 1) not in capped:
                continue
            d = (pts[1] - pts[0]) if i == 0 else (pts[-1] - pts[-2])
            ring = [lb[i], rb[i], rt[i]] + ([crown[i]] if ridge else []) + [lt[i]]
            m.face([v.co.copy() for v in ring], "white", d * s)
    if lod.get("piers"):
        t = Vector((1, 0, 0))
        nrm = Vector((0, 1, 0))
        for x, s in ((GATE[0] - PIER[0] / 2, -1), (GATE[1] + PIER[0] / 2, 1)):
            c = Vector((x, WALL_Y, 0))
            m.block(c, t, nrm, PIER[0] / 2, PIER[1], DROP, PIER[2], "white", top=False, bottom=False, back=True)
            # A pyramid cap on the pier.
            z1 = PIER[2]
            corners = [c + t * a * PIER[0] / 2 + nrm * b * PIER[1] + Vector((0, 0, z1))
                       for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            apex = c + Vector((0, 0, z1 + 0.12))
            for i in range(4):
                e = (corners[i] + corners[(i + 1) % 4]) / 2 - c
                m.face([corners[i], corners[(i + 1) % 4], apex], "stone", Vector((e.x, e.y, 0.3)))


def body_far():
    """LOD2 (from 400 m, where 0.31 m is about a pixel): a hexagonal shaft keeping the plinth, the red
    band and the windows, the corbel band in stone, the deck, a one-sided railing band, the watch room,
    the eave and dome as one lathe, an octahedral copper ball and the finial as a post, the yard top and
    the wall as four runs without the gate."""
    m = Mesh()
    seg = 6
    m.lathe([(plinth_radius(DROP), DROP), (plinth_radius(PLINTH_TOP), PLINTH_TOP), (radius(PLINTH_TOP), PLINTH_TOP),
             (radius(RED[0]), RED[0]), (radius(RED[1]), RED[1]), (radius(H - CORBEL_H), H - CORBEL_H),
             (GAL_R - 0.1, GAL_Z0 - 0.02)], seg, ["plinth", "plinth", "white", "red", "white", "stone"], smooth=False)
    c, t, u, n = facet(0.0, 0.0, seg, plinth_radius)
    hw = DOOR_W / 2
    m.face([c + t * -hw + n * 0.02 + Vector((0, 0, YARD_TOP)), c + t * hw + n * 0.02 + Vector((0, 0, YARD_TOP)),
            c + t * hw + n * 0.02 + Vector((0, 0, DOOR_H)), c + t * -hw + n * 0.02 + Vector((0, 0, DOOR_H))], "door", n)
    for az, z0, w, h in WINDOWS:
        window(m, az, z0, w, h, False, seg)
    m.lathe([(GAL_R - 0.1, GAL_Z0 - 0.02), (GAL_R, GAL_Z1), (WATCH_R, GAL_Z1)], seg, ["iron", "iron"], smooth=False)
    m.lathe([(RAIL_R, GAL_Z1), (RAIL_R, GAL_Z1 + RAIL_H * 0.8)], seg, ["iron"], smooth=False)
    m.lathe([(WATCH_R, GAL_Z1), (WATCH_R, WATCH_Z1)], seg, ["iron"], smooth=False)
    m.lathe([(EAVE_R, LANT_Z1), (EAVE_R, EAVE_Z1), ((EAVE_R - 0.06) * 0.6, EAVE_Z1 + DOME_H * 0.8)], seg,
            ["iron", "iron"], caps=("iron", None), smooth=False)
    # The dome's crown as a pyramid to the ball, and the copper ball as an octahedron.
    crown = m.ring((0, 0, EAVE_Z1 + DOME_H * 0.8), (EAVE_R - 0.06) * 0.6, seg)
    apex = Vector((0, 0, EAVE_Z1 + DOME_H))
    for k in range(seg):
        a, b = crown[k], crown[(k + 1) % seg]
        m.face([a, b, apex], "iron", (a + b) / 2 - Vector((0, 0, EAVE_Z1)))
    c = Vector((0, 0, EAVE_Z1 + DOME_H + BALL_R))
    oct_ = [c + Vector(v) * BALL_R for v in ((1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0))]
    for s in (-1, 1):
        pole = c + Vector((0, 0, s * BALL_R))
        for i in range(4):
            a, b = oct_[i], oct_[(i + 1) % 4]
            m.face([a, b, pole], "copper", (a + b) / 2 + pole - 2 * c)
    m.bar((0, 0, EAVE_Z1 + DOME_H + 2 * BALL_R), (0, 0, FINIAL_TOP), (0.05, 0.05), (1, 0, 0), "iron", caps=(False, True))
    m.face([Vector((x, y, YARD_TOP)) for x, y in yard_outline(4)], "gravel", (0, 0, 1))
    top_z = YARD_TOP + WALL_H
    runs = [[(0.0, WALL_Y), (-WALL_R, WALL_R * 0.55), (-WALL_R, -WALL_R * 0.55), (0.0, -WALL_Y)],
            [(0.0, -WALL_Y), (COTTAGE_FRONT_X + 0.05, -WALL_Y)], [(0.0, WALL_Y), (COTTAGE_FRONT_X + 0.05, WALL_Y)]]
    for run in runs:
        for a, b in zip(run, run[1:]):
            a, b = Vector((*a, 0.0)), Vector((*b, 0.0))
            nn = Vector((-(b - a).y, (b - a).x, 0)).normalized() * (WALL_T / 2)
            z0, z1 = Vector((0, 0, DROP)), Vector((0, 0, top_z))
            m.face([a + nn + z0, b + nn + z0, b + nn + z1, a + nn + z1], "white", nn)
            m.face([a - nn + z0, b - nn + z0, b - nn + z1, a - nn + z1], "white", -nn)
    return m.obj(f"{P}_lod2")


def body(i):
    if i == 2:
        return body_far()
    lod = LOD[i]
    m = Mesh()
    tally, last = {}, 0

    def mark(part):
        nonlocal last
        n = sum(len(f.verts) - 2 for f in m.bm.faces)
        tally[part], last = n - last, n

    shaft(m, lod)
    mark("shaft")
    door(m, lod["frames"], lod["seg"])
    mark("door")
    for az, z0, w, h in WINDOWS:
        window(m, az, z0, w, h, lod["frames"], lod["seg"])
    mark("windows")
    gallery(m, lod)
    mark("gallery")
    lantern(m, lod)
    mark("lantern")
    yard(m, lod)
    wall(m, lod, ridge=lod["frames"])
    mark("yard")
    print(f"{P}_lod{i} parts {tally}")
    return m.obj(f"{P}_lod{i}")


def bullseye(m, s, apothem, steps):
    """A bullseye panel facing s * X: a flat outer ring and, at LOD0, a flat inner octagon stepped
    proud of it (every face points straight along the beam axis)."""
    x0 = s * (apothem + 0.03)
    ns = 8 if steps == 1 else 6
    ring_o = [Vector((x0, 0.28 * math.cos(2 * math.pi * k / ns), 0.28 * math.sin(2 * math.pi * k / ns))) for k in range(ns)]
    if steps == 1:
        m.face(ring_o, "lens_glass", (s, 0, 0))
        return
    x1 = s * (apothem + 0.06)
    ring_i = [Vector((x0, 0.15 * math.cos(2 * math.pi * k / ns), 0.15 * math.sin(2 * math.pi * k / ns))) for k in range(ns)]
    for k in range(ns):
        j = (k + 1) % ns
        m.face([ring_o[k], ring_o[j], ring_i[j], ring_i[k]], "lens_glass", (s, 0, 0))
    inner = [Vector((x1, p.y, p.z)) for p in ring_i]
    m.face(inner, "lens_glass", (s, 0, 0))
    for k in range(ns):
        j = (k + 1) % ns
        mid = (ring_i[k] + ring_i[j]) / 2
        m.face([ring_i[k], ring_i[j], inner[j], inner[k]], "lens_glass", Vector((0, mid.y, mid.z)))


def lamp(i):
    """The lamp head in its part node's frame: origin at the lens centre, the lens axis along local +Z
    (runtime +Y, the spin axis), a faceted drum of glass prism bands between iron collars, with a
    bullseye panel on +X and on -X (the beam axis)."""
    m = Mesh()
    r0, r1 = LENS_R * 0.78, LENS_R
    if i == 2:
        m.lathe([(r1, -LENS_HALF), (r1, LENS_HALF)], 4, ["lens_glass"], caps=("iron", "iron"), smooth=False)
    else:
        lod = LOD[i]
        seg = lod["lens_seg"]
        if lod["lens_bands"] == 8:
            # Prism rings: a sawtooth of steps above and below the straight bullseye belt.
            h = LENS_HALF
            prof = [(r0, -h), (r1 * 0.9, -h * 0.78), (r1 * 0.84, -h * 0.74), (r1, -h * 0.4), (r1, h * 0.4),
                    (r1 * 0.84, h * 0.74), (r1 * 0.9, h * 0.78), (r0 * 0.96, h * 0.92), (r0, h)]
        else:
            prof = [(r0, -LENS_HALF), (r1, -LENS_HALF * 0.35), (r1, LENS_HALF * 0.35), (r0, LENS_HALF)]
        m.lathe(prof, seg, ["lens_glass"] * (len(prof) - 1), smooth=False)
        cr = r0 + 0.05
        m.lathe([(cr, -LENS_HALF - 0.08), (cr, -LENS_HALF + 0.02)], seg, ["iron"])  # its ends face the pedestal
        m.lathe([(cr, LENS_HALF - 0.02), (cr, LENS_HALF + 0.08)], seg, ["iron"])  # and the lantern's ceiling
        apothem = r1 * math.cos(math.pi / seg)
        for s in (-1, 1):
            bullseye(m, s, apothem, lod["bulls"])
    o = m.obj(f"{P}_lamp_lod{i}", location=(0.0, 0.0, LENS_Z))
    o["kind"] = "lamp"
    return o
