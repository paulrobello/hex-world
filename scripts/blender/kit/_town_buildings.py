"""Town street buildings: the shared parts behind town_house.py and town_shop.py (docs/kit/town-contract.md,
owner-approved refs assets-source/refs/town_street).

Frame: Blender (x, y, z) exports as runtime (x, z, -y). The origin is at ground level in the middle of
the frontage, on the front wall's plane: the front wall stands at x = 0 and faces +x, the building runs
back to x = BACK. `check_envelope` holds every LOD's vertices to the contract's box. The stone threshold
in front of the wall stops at x = FRONT; the pavement's back edge is at x = 0.40 on the tile.

Family conventions kept (_house.py, _house_longhouse.py, _factory.py): isotropic surfaces sample the
world-space `plaster` set tinted per slot, brick samples the `brick` set, directional detail (tile courses,
framing, joinery, glazing bars) is geometry, joinery and glass are colour-only, and the one unique map is a
1024² masks atlas shared by the three LODs, each baked onto its own islands. LODs are rebuilt from the same
numbers at lower detail. Boxes come from `_factory.Mesh`, which builds faces in a fixed order.

A roof slope is a straight run of courses from an eave point to the ridge, in a 2D frame (h, z) placed by
`Sweep`. Members on one wall stand at slightly different depths (rails, posts, braces), so crossing members
never share a plane."""
import math
import os
import pathlib
import sys

import bpy
from mathutils import Vector

import _factory as f
from _factory import DROP, X, Y, Z, Mesh
from _house import PLASTER_LIN, PLINTH_OUT, Wall
from _house_longhouse import beam, density_by_slot
from lib import bake, budgets, export, scene, uv

__all__ = ["DROP", "X", "Y", "Z", "Mesh", "Wall", "beam"]

FRONT, BACK = 0.35, -5.8  # contract: nothing in front of or behind these
THRESHOLD_TOP = 0.20
PLINTH_TOP = 0.48  # the family's 0.32 would leave 12 cm of brick over the threshold
MASK_SIZE = 1024
AO_DIST = 0.6
# bakery_shop's island gap (6 px) and 2 px bake margin: with this many thin members the gap sets the density.
UV_MARGIN = 0.006
f.BAKE_MARGIN = 2
LOD_UV_SCALE = (1.0, 0.6, 0.4)
KICK, SLAB = 0.03, 0.14  # how far a course's butt stands proud; the roof slab's vertical thickness
RAIL, POST, STUD, BRACE = 0.06, 0.053, 0.046, 0.039  # how far each kind of member stands proud


class Sweep:
    """Placement of a roof slope: its (h, z) section runs along the horizontal direction `h` from
    `origin` and is swept along `s`."""

    def __init__(self, origin, h, s):
        self.o, self.h, self.s = Vector(origin), Vector(h), Vector(s)

    def at(self, p, s):
        return self.o + self.h * p[0] + Z * p[1] + self.s * s

    def dir(self, v):
        return self.h * v[0] + Z * v[1]


def slope(m, slot, sw, eave, ridge, courses, s0, s1, caps=(False, False), soffit=None, verge=()):
    """One roof slope from `eave` to `ridge` (points (h, z) on its surface). s0 and s1 are the sweep
    ends as functions of the height z (a verge is constant, an end on another roof is not). `caps`: end
    faces at s0 and s1. `soffit`: (h of the wall line, from s, to s) for the eave's underside. `verge`:
    sweep spans whose underside shows."""
    e, r = Vector(eave), Vector(ridge)
    n = max(courses, 1)
    kick = KICK if courses else 0.0
    step = (r - e) / n
    u = step.normalized()
    nrm = Vector((-u.y, u.x)) if u.x > 0 else Vector((u.y, -u.x))
    if nrm.y < 0:
        nrm = -nrm
    n3, u3 = sw.dir(nrm), sw.dir(u)

    def strip(a, b, expect):
        m.face([sw.at(a, s0(a.y)), sw.at(a, s1(a.y)), sw.at(b, s1(b.y)), sw.at(b, s0(b.y))], slot, expect)

    for k in range(n):
        a, b = e + step * k + nrm * kick, e + step * (k + 1)
        if k and kick:
            strip(e + step * k, a, -u3)
        strip(a, b, n3)
    down = Vector((0.0, SLAB))
    out = Vector((-math.copysign(1.0, u.x), 0.0))
    strip(e - down, e + nrm * kick, sw.dir(out))
    if soffit is not None:
        hw, ya, yb = soffit
        w = e + (r - e) * ((hw - e.x) / (r.x - e.x)) - down
        q = e - down
        m.face([sw.at(q, ya), sw.at(q, yb), sw.at(w, yb), sw.at(w, ya)], slot, -Z)
    for ya, yb in verge:
        a, b = e - down, r - down
        m.face([sw.at(a, ya), sw.at(a, yb), sw.at(b, yb), sw.at(b, ya)], slot, -Z)
    for on, s, d in ((caps[0], s0, -sw.s), (caps[1], s1, sw.s)):
        if on:
            # A straight top edge at the course butts' height: the wedges under the kicked tiles close
            # behind it, for 2 triangles instead of 2 per course.
            up = nrm * kick
            m.face([sw.at(p, s(p.y)) for p in (e - down, e + up, r + up, r - down)], slot, d)


def ridge_cap(m, slot, sw, ridge, slopes, s0, s1, ends=(True, True), half=0.13, lift=0.035):
    """Ridge tiles: two faces following the slopes (rise per metre `slopes`, on the -h and +h side) `lift`
    over them, with their butts and closed ends."""
    r = Vector(ridge) + Vector((0.0, lift + 0.02))
    a = r + Vector((-half, -half * slopes[0]))
    b = r + Vector((half, -half * slopes[1]))
    for p, d in ((a, -1.0), (b, 1.0)):
        q = p - Vector((0.0, lift + 0.03))
        m.face([sw.at(p, s0), sw.at(p, s1), sw.at(r, s1), sw.at(r, s0)], slot, sw.dir(Vector((d * 0.7, 0.7))))
        m.face([sw.at(p, s0), sw.at(p, s1), sw.at(q, s1), sw.at(q, s0)], slot, sw.dir(Vector((d, 0.0))))
    for on, s, d in ((ends[0], s0, -sw.s), (ends[1], s1, sw.s)):
        if on:
            q = Vector((0.0, lift + 0.03))
            m.face([sw.at(p, s) for p in (a - q, b - q, b, r, a)], slot, d)


def plinth(m, yl, yr, xb, slot, gap=None):
    """The low base round the walls (front x = 0, back xb, sides yl and yr), PLINTH_OUT proud, with its
    ledge. `gap`: (y0, y1) left open on the front for the door."""
    o = PLINTH_OUT
    runs = [((0.0, yl - o), (0.0, yr + o), X)] if gap is None else [
        ((0.0, yl - o), (0.0, gap[0]), X), ((0.0, gap[1]), (0.0, yr + o), X)]
    runs += [((o, yr), (xb - o, yr), Y), ((xb, yr + o), (xb, yl - o), -X), ((xb - o, yl), (o, yl), -Y)]
    for a, b, n in runs:
        a, b = Vector((*a, 0.0)), Vector((*b, 0.0))
        d = n * o
        m.face([a + d + Z * DROP, b + d + Z * DROP, b + d + Z * PLINTH_TOP, a + d + Z * PLINTH_TOP], slot, n)
        m.face([a + d + Z * PLINTH_TOP, b + d + Z * PLINTH_TOP, b + Z * PLINTH_TOP, a + Z * PLINTH_TOP], slot, Z)


def flat(m, wall, u0, z0, u1, z1, out, slot):
    """An upright rectangle on a wall, `out` proud of it."""
    m.face([wall.p(u0, z0, out), wall.p(u1, z0, out), wall.p(u1, z1, out), wall.p(u0, z1, out)], slot, wall.n)


def block(m, wall, u0, z0, u1, z1, proud, slot, base=0.0, drop=()):
    """A block on a wall between (u0, z0) and (u1, z1), from `base` to `proud`; no face against the wall."""
    c = wall.p((u0 + u1) / 2, (z0 + z1) / 2, (base + proud) / 2)
    m.box(c, wall.t, Z, wall.n, (u1 - u0, z1 - z0, proud - base), slot, drop=(-wall.n, *drop))


def ring(m, wall, u0, z0, u1, z1, width, proud, back, slot, outer=True, wall_out=0.0):
    """A rectangular frame round the opening (u0, z0)-(u1, z1): its face `proud`, its inner returns down to
    `back`, and (outer) its outer sides down to `wall_out`."""
    o = [(u0 - width, z0 - width), (u1 + width, z0 - width), (u1 + width, z1 + width), (u0 - width, z1 + width)]
    i_ = [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]
    dirs = (-Z, wall.t, Z, -wall.t)
    for k in range(4):
        j = (k + 1) % 4
        m.face([wall.p(*o[k], proud), wall.p(*o[j], proud), wall.p(*i_[j], proud), wall.p(*i_[k], proud)], slot, wall.n)
        if back < proud - 1e-6:
            m.face([wall.p(*i_[k], proud), wall.p(*i_[j], proud), wall.p(*i_[j], back), wall.p(*i_[k], back)], slot, -dirs[k])
        if outer:
            m.face([wall.p(*o[k], proud), wall.p(*o[j], proud), wall.p(*o[j], wall_out), wall.p(*o[k], wall_out)], slot, dirs[k])


def bars(m, wall, u0, z0, u1, z1, cols, rows, width, out, slot):
    """Glazing bars or leads over a pane: front faces only, uprights a hair behind the crossbars."""
    for k in range(1, cols):
        u = u0 + (u1 - u0) * k / cols
        flat(m, wall, u - width / 2, z0, u + width / 2, z1, out, slot)
    for k in range(1, rows):
        z = z0 + (z1 - z0) * k / rows
        flat(m, wall, u0, z - width / 2, u1, z + width / 2, out + 0.002, slot)


def curve(m, wall, a, b, corner, width, proud, slot, segs, sides=True):
    """A curved brace on a wall from a to b (u, z), bending toward `corner` (a quadratic curve): its
    front face and (sides) its two long sides; its ends butt into other members."""
    a, b, c = Vector(a), Vector(b), Vector(corner)
    pts = []
    for k in range(segs + 1):
        t = k / segs
        p = a * (1 - t) ** 2 + c * (2 * t * (1 - t)) + b * t ** 2
        d = ((c - a) * (1 - t) + (b - c) * t).normalized()
        w = Vector((-d.y, d.x)) * (width / 2)
        pts.append((p + w, p - w, w))
    for (p0, q0, w0), (p1, q1, _) in zip(pts, pts[1:]):
        m.face([wall.p(*p0, proud), wall.p(*p1, proud), wall.p(*q1, proud), wall.p(*q0, proud)], slot, wall.n)
        if sides:
            side = wall.t * w0.x + Z * w0.y
            m.face([wall.p(*p0), wall.p(*p1), wall.p(*p1, proud), wall.p(*p0, proud)], slot, side)
            m.face([wall.p(*q0), wall.p(*q1), wall.p(*q1, proud), wall.p(*q0, proud)], slot, -side)


def pot(m, c, r, h, lod, slot, dark):
    """A clay chimney pot standing at c: slightly tapered, with a flared rim at LOD0 and a dark mouth."""
    seg = 6 if lod == 0 else 5
    bands = [((r, 0.0), (r * 0.84, h * 0.76)), ((r * 0.84, h * 0.76), (r * 1.08, h))] if lod == 0 else [((r, 0.0), (r * 0.95, h))]

    def at(k, rr, z):
        a = 2 * math.pi * (k + 0.5) / seg
        return Vector(c) + Vector((rr * math.cos(a), rr * math.sin(a), z))

    for (r0, z0), (r1, z1) in bands:
        for k in range(seg):
            mid = at(k + 0.5, 1.0, 0.0) - Vector(c)
            m.face([at(k, r0, z0), at(k + 1, r0, z0), at(k + 1, r1, z1), at(k, r1, z1)], slot, mid)
    m.face([at(k, bands[-1][1][0], h) for k in range(seg)], slot, Z)
    if lod == 0:
        m.face([at(k, r * 0.8, h + 0.004) for k in range(seg)], dark, Z)


def stack_top(m, c, ax, ay, sx, sy, z, lod, brick, stone):
    """The head of a brick stack whose shaft ends at height z: an oversailing brick course and a stone
    cap. Returns the cap's top."""
    x, y = c
    if lod == 2:
        return z
    m.box((x, y, z + 0.07), ax, ay, Z, (sx + 0.12, sy + 0.12, 0.14), brick)
    m.box((x, y, z + 0.18), ax, ay, Z, (sx + 0.04, sy + 0.04, 0.08), stone, drop=(-Z,))
    return z + 0.22


def gutter(m, x, z, y0, y1, slot, sgn):
    """A cast-iron eaves gutter along y at the eave line x (sgn +1 front, -1 back): its face, underside and
    inside, with closed ends."""
    w, h = 0.1, 0.085
    a, b = x, x + sgn * w
    m.face([(b, y0, z - h), (b, y1, z - h), (b, y1, z), (b, y0, z)], slot, X * sgn)
    m.face([(a, y0, z - h), (a, y1, z - h), (b, y1, z - h), (b, y0, z - h)], slot, -Z)
    m.face([(a, y0, z - 0.015), (a, y1, z - 0.015), (b, y1, z - 0.015), (b, y0, z - 0.015)], slot, Z)
    for y, d in ((y0, -Y), (y1, Y)):
        m.face([(a, y, z - h), (b, y, z - h), (b, y, z), (a, y, z)], slot, d)


def downpipe(m, wall, u, z0, z1, slot, lod, out=0.03, hopper=False, collar=True, back=0.0):
    """A square-section iron downpipe whose face stands `out` + 8 cm off the wall, its sides running back to
    `back` (the plane behind it), with a collar and (hopper) a rainwater
    head at LOD0."""
    r = 0.04
    block(m, wall, u - r, z0, u + r, z1, out + 2 * r, slot, base=back, drop=(Z, -Z))
    if lod == 0:
        if collar:
            z = z0 + (z1 - z0) * 0.55
            block(m, wall, u - r - 0.015, z - 0.03, u + r + 0.015, z + 0.03, out + 2 * r + 0.012, slot, base=back)
        if hopper:
            block(m, wall, u - 0.1, z1 - 0.02, u + 0.1, z1 + 0.17, out + 2 * r + 0.03, slot, base=0.0)


def check_envelope(piece, lods, half):
    """Every LOD inside the contract's box (0.1 mm slack for float32)."""
    for o in lods:
        xs, ys, zs = zip(*[v.co[:] for v in o.data.vertices])
        print(f"{o.name}: x {min(xs):.3f}..{max(xs):.3f} y {min(ys):.3f}..{max(ys):.3f} z {min(zs):.3f}..{max(zs):.3f}")
        assert min(xs) >= BACK - 1e-4 and max(xs) <= FRONT + 1e-4, (piece, o.name, "depth", min(xs), max(xs))
        assert min(ys) >= -half - 1e-4 and max(ys) <= half + 1e-4, (piece, o.name, "frontage", min(ys), max(ys))


def unwrap(lods):
    """One atlas over every LOD, the coarser LODs' islands scaled down before packing (bakery_shop.unwrap)."""
    scene.select_only(lods)
    for o in lods:
        o.data.uv_layers.new(name="UVMap")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=1.152, island_margin=UV_MARGIN, area_weight=0.2)
    bpy.ops.object.mode_set(mode="OBJECT")
    for o, k in zip(lods, LOD_UV_SCALE):
        for d in o.data.uv_layers["UVMap"].data:
            d.uv = d.uv * k
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, margin_method="FRACTION", margin=UV_MARGIN)
    bpy.ops.object.mode_set(mode="OBJECT")


def build_piece(piece, build, looks, half, box, lod2_drops, generator, layout):
    """The whole export stage. `looks`: {suffix: (manifest colour, roughness, hooks, set or None)};
    `half`: half the frontage; `box`: the collider's (lo, hi); `lod2_drops`: {suffix: reason}."""
    out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
    skip_bake = os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    root = scene.empty(piece)
    scale = {"plaster": PLASTER_LIN, "brick": 1.0, None: 1.0}
    names, mats = f.make_materials(
        piece, {k: (tuple(c * scale[s] for c in col), rough, hk) for k, (col, rough, hk, s) in looks.items()})
    slot = dict(zip(looks, names))
    lods = [build(i, Mesh(names), slot).obj(f"{piece}_lod{i}", mats) for i in range(3)]
    tris = f.tris(lods)
    print(f"{piece}: tris per LOD {tris} (LOD1 {tris[1] / tris[0]:.3f}, LOD2 {tris[2] / tris[0]:.3f})")
    if os.environ.get("HEXW_TB_DRAFT") != "1":
        budgets.check(tris, "prop", piece)
        check_envelope(piece, lods, half)
        present = [{names[p.material_index] for p in o.data.polygons} for o in lods]
        assert present[1] == present[0] == set(names), ("LOD1 slots", set(names) - present[1], set(names) - present[0])
        assert present[0] - present[2] == {slot[k] for k in lod2_drops}, ("LOD2 drops", present[0] - present[2])
    unwrap(lods)
    density = {o.name: uv.measure_texel_density(o, MASK_SIZE) for o in lods}
    per_slot = {f"lod{i}": density_by_slot(o, MASK_SIZE, names, piece) for i, o in enumerate(lods)}
    print(f"{piece}: masks px/m per slot {per_slot}")
    signature = bake.receiver_signature(lods)
    hooks = [looks[k][2] for k in looks]
    stats = None if skip_bake else f.bake_masks(piece, out, lods, lods, names, hooks, MASK_SIZE, AO_DIST)
    for o in lods:
        o.data.shade_flat()
        o.parent = root
    f.box_collider(f"{piece}_collider", *box).parent = root
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=f.SAMPLES, marginPx=f.BAKE_MARGIN,
                           aoDistanceM=AO_DIST, channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                           texelDensityPxPerM=density[f"{piece}_lod0"], masksDensityPxPerM=density,
                           masksDensityBySlot=per_slot, uvMargin=UV_MARGIN, lodUvScale=list(LOD_UV_SCALE),
                           maskStats=stats, skipped=skip_bake, lod2Drops={slot[k]: v for k, v in lod2_drops.items()},
                           layout=layout)
