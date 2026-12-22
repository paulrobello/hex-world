"""Shared code of the P6 factory tile's pieces (factory_works, factory_yard).

Owner-approved references: assets-source/refs/factory (PQ14 O1, 2026-12-20: "The tile follows ref-1
(Victorian red-brick works, sawtooth slate roof, 25 m chimney, sett yard behind a brick wall, road
stub on one edge); ref-2 for the brick, window and chimney detail. Chimney smoke is a runtime effect").

Tile layout (data/tiles/factory.ron, runtime tile frame x east, z south; every piece at yaw 0, so its
own frame is the tile frame moved to its pivot): the bakery's straight road from edge 0 to edge 3
(road_straight_center), the works along its north side with its chimney stack engaged at the back of
its east gable (factory_works carries it, owner 2026-12-21: "The chimney should be coming out of the
factory"), and the walled sett yard beside that gable (its cart doors open onto it, a gate onto the
road verge), whose north wall butts into the stack. North of
a through road the hex leaves no room for ref-1's yard between the works and the road (the verge sink
reaches z = -4.6 and the hex narrows to its north corner at z = -16), so the yard sits beside the works
as in ref-3.

Materials: walls sample the world-space `brick` set (`mat_brick.py`): `kit_common.wesl` `tile_frame`
maps a vertical face with U along the wall and V down it, so courses stay level on every wall at any
yaw. The chimney shaft is a surface of revolution, where that frame degenerates, so it samples the set
on UV0 through `tileUvScale` (as tree bark): U is metric arc length (a whole number of tiles round each
band) and V is height, scaled by `UV_PER_M` into the masks atlas, and K = 1 / (UV_PER_M x tileM)
(`lathe`, `pack_strip`).
Stone dressings and slate sample the `plaster` set tinted; glass, iron, timber are colour-only. Each
piece bakes one unique `masks` map (R snow, G porosity, B night on the glass, A AO).

Frame as every kit piece: Blender (x, y, z) exports as runtime (x, z, -y); faces below the meadow
cap's deepest relief (-0.25 m) start at DROP."""
import math
import os

import bmesh
import bpy
import numpy as np
from mathutils import Vector

from lib import bake, geom, materials, scene

import _house

DROP = -0.35
X, Y, Z = Vector((1.0, 0.0, 0.0)), Vector((0.0, 1.0, 0.0)), Vector((0.0, 0.0, 1.0))
SAMPLES = 64
BAKE_MARGIN = 4
TILE_M = 2.0  # brick and setts sets: 1024² over 2 m
PLASTER_LIN = _house.PLASTER_LIN
BRICK_LIN = 0.17  # mean linear luma of brick.albedo.png, for Blender-side colours only

# Tile layout, runtime tile frame (x, z) of each piece's pivot (data/tiles/factory.ron).
WORKS_AT = (-3.4, -7.7)
YARD_AT = (5.9, -7.25)
# The chimney stack's axis in the works' Blender frame: 0.45 m past its east gable (x 5.4) and 0.45 m
# in from its back wall (y 2.4), so the gable's back corner stands inside the stack.
STACK_XY = (5.85, 1.95)
STACK_BASE_R = 1.08  # the stack's stone base course, its widest


def stack_in(piece_at):
    """STACK_XY in the Blender frame of the piece at tile position piece_at (runtime x, z)."""
    tx, tz = WORKS_AT[0] + STACK_XY[0], WORKS_AT[1] - STACK_XY[1]
    return tx - piece_at[0], -(tz - piece_at[1])

# Shared material looks (linear colour, roughness) and masks hooks (snow, porosity, night).
STONE = ((0.74, 0.66, 0.52), 0.85)
SLATE = ((0.16, 0.17, 0.19), 0.7)
IRON = ((0.03, 0.03, 0.032), 0.5)
GLASS = ((0.2, 0.16, 0.1), 0.2)
HOOK_BRICK = (1.0, 0.45, 0.0)
HOOK_STONE = (1.0, 0.4, 0.0)
HOOK_IRON = (0.6, 0.15, 0.0)
HOOK_GLASS = (0.0, 0.05, 1.0)


class Mesh:
    """bmesh accumulator with per-face slot indices. Every primitive is built face by face in a fixed
    order (`_house.Mesh.box` removes faces while iterating a set, which broke determinism on the well).
    `face` takes points or BMVerts, so lathes share their ring vertices and shade smooth."""

    def __init__(self, slots):
        self.bm = bmesh.new()
        self.slots = list(slots)
        self.idx = {n: i for i, n in enumerate(self.slots)}
        self.uv = {}  # face index -> {vertex: UV} (analytic layouts), else unwrapped later

    def face(self, pts, slot, expect=None, uvs=None):
        vs = [p if isinstance(p, bmesh.types.BMVert) else self.bm.verts.new(Vector(p)) for p in pts]
        f = self.bm.faces.new(vs)
        f.material_index = self.idx[slot]
        if expect is not None:
            f.normal_update()
            if f.normal.dot(Vector(expect)) < 0:
                f.normal_flip()
        if uvs is not None:
            self.uv[len(self.bm.faces) - 1] = dict(zip(vs, uvs))  # by vertex: a flip reorders loops
        return f

    def box(self, center, ax, ay, az, size, slot, drop=()):
        """Box along the right-handed frame (ax, ay, az), size (sx, sy, sz); faces whose outward normal
        points along any `drop` direction are left out. Faces in a fixed order (`_house_well.box`)."""
        ax, ay, az = Vector(ax).normalized(), Vector(ay).normalized(), Vector(az).normalized()
        assert ax.cross(ay).dot(az) > 0.99, (ax, ay, az)
        c = Vector(center)
        half = (ax * (size[0] / 2), ay * (size[1] / 2), az * (size[2] / 2))
        for i in range(3):
            a, b = half[(i + 1) % 3], half[(i + 2) % 3]
            for sgn in (1.0, -1.0):
                n = half[i].normalized() * sgn
                if any(n.dot(Vector(d)) > 0.9 for d in drop):
                    continue
                f = c + half[i] * sgn
                self.face([f - a - b, f + a - b, f + a + b, f - a + b], slot, n)

    def prism(self, a, b, up, w, h, slot, caps=(True, True), drop_down=False):
        """A bar from a to b, width w across, height h along `up` (made square to the bar), centred
        on the line a-b. drop_down leaves out the face toward -up (sitting on something)."""
        a, b = Vector(a), Vector(b)
        t = (b - a).normalized()
        n1 = (Vector(up) - t * Vector(up).dot(t)).normalized()
        n2 = t.cross(n1)
        corners = ((1, 1), (-1, 1), (-1, -1), (1, -1))

        def ring(c):
            return [self.bm.verts.new(c + n2 * sw * w / 2 + n1 * sh * h / 2) for sw, sh in corners]

        ra, rb = ring(a), ring(b)
        for i in range(4):
            j = (i + 1) % 4
            mid_n = (n2 * (corners[i][0] + corners[j][0]) + n1 * (corners[i][1] + corners[j][1])).normalized()
            if drop_down and mid_n.dot(n1) < -0.9:
                continue
            self.face([ra[i], ra[j], rb[j], rb[i]], slot, mid_n)
        if caps[0]:
            self.face(list(ra), slot, -t)
        if caps[1]:
            self.face(list(rb), slot, t)

    def obj(self, name, mats, smooth_angle=None):
        """Triangulate and link. smooth_angle None: flat shading (crisp masonry); else smooth with
        sharp edges above that angle (lathes)."""
        uv_faces = dict(self.uv)
        if uv_faces:
            layer = self.bm.loops.layers.uv.new("UVMap")
            for i, f in enumerate(self.bm.faces):
                if i in uv_faces:
                    for loop in f.loops:
                        loop[layer].uv = uv_faces[i][loop.vert]
        bmesh.ops.triangulate(self.bm, faces=self.bm.faces)
        for f in self.bm.faces:
            f.smooth = smooth_angle is not None
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        if smooth_angle is not None:
            mesh.set_sharp_from_angle(angle=math.radians(smooth_angle))
        o = scene.link(bpy.data.objects.new(name, mesh))
        for m in mats:
            o.data.materials.append(m)
        return o


class Wall:
    """A flat wall face: outward normal n, horizontal tangent t = Z x n, the face through origin."""

    def __init__(self, n, origin):
        self.n = Vector(n).normalized()
        self.t = Z.cross(self.n)
        self.o = Vector(origin)

    def p(self, u, z, out=0.0):
        return self.o + self.t * u + Z * z + self.n * out


def arch_points(u, z0, w, h, seg):
    """(u, z) outline of an arched opening, counter-clockwise from the bottom left: the sill corners,
    then the round head of radius w / 2 springing at z0 + h - w / 2."""
    r = w / 2
    zs = z0 + h - r
    pts = [(u - r, z0), (u + r, z0)]
    for k in range(seg + 1):
        a = math.pi * k / seg
        pts.append((u + r * math.cos(a), zs + r * math.sin(a)))
    return pts


def arched_window(m, wall, u, z0, w, h, s, detail):
    """A tall round-headed iron-framed window (ref-2): glass just proud of the wall, a proud brick arch
    ring, a stone sill and keystone; at LOD0 an iron mullion and two transoms. s: slot names."""
    seg = 6 if detail == 0 else 3
    pts = arch_points(u, z0, w, h, seg)
    m.face([wall.p(a, b, 0.012) for a, b in pts], s["glass"], wall.n)
    if detail == 2:
        return
    r, zs = w / 2, z0 + h - w / 2
    if detail == 0:
        ring_w, proud = 0.13, 0.035
        for k in range(seg):
            a0, a1 = math.pi * k / seg, math.pi * (k + 1) / seg
            q = [(u + (r + d) * math.cos(a), zs + (r + d) * math.sin(a)) for d, a in
                 ((0.0, a0), (0.0, a1), (ring_w, a1), (ring_w, a0))]
            m.face([wall.p(a, b, proud) for a, b in q], s["brick"], wall.n)
        # Keystone, mullion and transoms.
        m.box(wall.p(u, zs + r + 0.08, 0.03), wall.t, Z, wall.n, (0.16, 0.24, 0.06), s["stone"], drop=(-wall.n,))
        for bu, bz, bw, bh in ((u, (z0 + zs) / 2 + 0.2, 0.05, zs - z0 + 0.35),
                               (u, z0 + (zs - z0) * 0.36, w, 0.05), (u, z0 + (zs - z0) * 0.72, w, 0.05)):
            c = wall.p(bu, bz, 0.03)
            m.face([c - wall.t * bw / 2 - Z * bh / 2, c + wall.t * bw / 2 - Z * bh / 2,
                    c + wall.t * bw / 2 + Z * bh / 2, c - wall.t * bw / 2 + Z * bh / 2], s["iron"], wall.n)
    # Stone sill.
    m.box(wall.p(u, z0 - 0.06, 0.06), wall.t, Z, wall.n, (w + 0.2, 0.12, 0.12), s["stone"],
          drop=(-wall.n, -Z))


def arched_door(m, wall, u, w, h, s, detail, z0=0.0):
    """Round-headed timber doors (ref-2's cart doors, a plain door at a smaller w): the leaves set in
    3 cm, a stone surround ring, at LOD0 the meeting stile and two iron strap hinges per leaf."""
    seg = 6 if detail == 0 else 3
    pts = arch_points(u, z0, w, h, seg)
    m.face([wall.p(a, b, 0.01) for a, b in pts], s["timber"], wall.n)
    if detail == 2:
        return
    r, zs = w / 2, z0 + h - w / 2
    ring_w, proud = 0.16, 0.04
    for k in range(seg):
        a0, a1 = math.pi * k / seg, math.pi * (k + 1) / seg
        q = [(u + (r + d) * math.cos(a), zs + (r + d) * math.sin(a)) for d, a in
             ((0.0, a0), (0.0, a1), (ring_w, a1), (ring_w, a0))]
        m.face([wall.p(a, b, proud) for a, b in q], s["stone"], wall.n)
    for side in (-1, 1):
        c = wall.p(u + side * (r + ring_w / 2), (z0 + zs) / 2, proud / 2)
        m.box(c, wall.t, Z, wall.n, (ring_w, zs - z0, proud), s["stone"], drop=(-wall.n,))
    if detail == 0:
        c = wall.p(u, (z0 + zs) / 2 + 0.2, 0.025)
        m.box(c, wall.t, Z, wall.n, (0.07, zs - z0 + 0.4, 0.03), s["timber"], drop=(-wall.n,))
        for side in (-1, 1):
            for hz in (z0 + 0.5, zs - 0.3):
                c = wall.p(u + side * r * 0.55, hz, 0.03)
                m.face([c - wall.t * r * 0.4 - Z * 0.04, c + wall.t * r * 0.4 - Z * 0.04,
                        c + wall.t * r * 0.4 + Z * 0.04, c - wall.t * r * 0.4 + Z * 0.04], s["iron"], wall.n)


def make_materials(piece, looks):
    """looks: {suffix: ((r, g, b), roughness, hooks)} -> (slot names, Blender materials)."""
    names, mats = [], []
    for sfx, (col, rough, _) in looks.items():
        n = f"{piece}_{sfx}"
        names.append(n)
        mats.append(materials.pbr_material(n, (*col, 1.0), rough))
    return names, mats


def bake_masks(piece, out, receivers, all_lods, names, hooks, mask_size, ao_dist, occluders=None):
    """AO onto every receiver (each on its own islands; the first bake clears), the hooks through one
    EMIT bake, packed into `<piece>.masks.png`; then the house family's fill of texels thin faces never
    covered, and the check that every LOD triangle samples a baked texel. occluders: {receiver name:
    objects that stay visible to shade its AO}. Returns the stats."""
    bake.setup_cycles(samples=SAMPLES)
    scn = bpy.context.scene
    scn.world = scn.world or bpy.data.worlds.new(piece)  # reset_scene leaves no world
    scn.world.light_settings.distance = ao_dist
    ao = bake.new_image(f"{piece}.ao", mask_size, non_color=True)
    for i, o in enumerate(receivers):
        bake.bake_to(o, "AO", ao, margin=BAKE_MARGIN, clear=i == 0, occluders=(occluders or {}).get(o.name, ()))
    ao_png = bake.save_png(ao, str(out / f"{piece}.ao.tmp.png"))
    mats = [bpy.data.materials[n] for n in names]
    keep = {m.name: tuple(m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value) for m in mats}
    for m, hk in zip(mats, hooks):
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*hk, 1.0)
    hk_img = bake.new_image(f"{piece}.hooks", mask_size, non_color=True)
    for i, o in enumerate(receivers):
        bake.bake_emit_input([], o, "Base Color", hk_img, margin=BAKE_MARGIN, clear=i == 0)
    hooks_png = bake.save_png(hk_img, str(out / f"{piece}.hooks.tmp.png"))
    for m in mats:
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = keep[m.name]
    _, hk = bake.load_png(hooks_png)
    masks_png = bake.make_masks(mask_size, hk[:, 0], hk[:, 1], hk[:, 2], ao_png, str(out / f"{piece}.masks.png"))
    os.remove(ao_png)
    os.remove(hooks_png)
    _, px = bake.load_png(masks_png)
    px, filled = _house.fill_unbaked(px, all_lods, mask_size, list(hooks))
    bake.write_png(mask_size, px, masks_png, non_color=True)
    _, px = bake.load_png(masks_png)
    covered = px[:, 1] > 0.01
    a = px[covered, 3]
    samples = _house.centroid_samples(all_lods, px, mask_size, names, piece)
    stats = {"aoMean": float(a.mean()), "aoP05": float(np.percentile(a, 5)),
             "nightTexels": int((px[:, 2] > 0.5).sum()), "coverage": float(covered.mean()),
             "filledTexels": filled, "centroids": samples}
    print(f"{piece}: masks {stats}")
    bad = {k: v["unbakedTris"] for k, v in samples.items() if v["unbakedTris"]}
    assert not bad, f"triangles on unbaked masks texels: {bad}"
    return stats


def box_collider(name, lo, hi):
    """An axis-aligned box collider (Blender frame) from lo to hi."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        for k in range(3):
            v.co[k] = (lo[k] + hi[k]) / 2 + v.co[k] * (hi[k] - lo[k])
    bmesh.ops.triangulate(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    o = scene.link(bpy.data.objects.new(name, mesh))
    o["collider"] = "box"
    return o


def tris(objs):
    return [geom.tri_count(o) for o in objs]


def lathe(m, centre, rings, spans, seg, shaft_slot, circ, uv_per_m, v0, flue_drop, flue_slot, hidden=None):
    """A surface of revolution about the vertical through `centre` (x, y): `rings` [(radius, z)]
    bottom to top, `spans[i]` the slot of the band from ring i to i + 1, seg segments round. Rings
    share their vertices (smooth shading). Faces on `shaft_slot` get analytic UVs: U the arc in metres
    at circumference `circ`, V the height above v0, both x uv_per_m (`pack_strip` places them). The
    top ring closes in a cone `flue_drop` down to the axis on `flue_slot` (the open flue's dark). A quad
    whose four corners pass `hidden` (inside a wall it is engaged in) is left out."""
    cx, cy = centre
    ring_v = []
    for r, z in rings:
        ring_v.append([m.bm.verts.new((cx + r * math.cos(2 * math.pi * k / seg), cy + r * math.sin(2 * math.pi * k / seg), z))
                       for k in range(seg)])
    for i in range(len(rings) - 1):
        (r0, z0), (r1, z1) = rings[i], rings[i + 1]
        assert z1 >= z0 - 1e-6, ("lathe rings run bottom to top", i)
        for k in range(seg):
            j = (k + 1) % seg
            q = [ring_v[i][k], ring_v[i][j], ring_v[i + 1][j], ring_v[i + 1][k]]
            if hidden is not None and all(hidden(v.co) for v in q):
                continue
            mid = sum((v.co for v in q), Vector()) / 4
            out = Vector((mid.x - cx, mid.y - cy, 0.0))
            if r1 < r0 - 0.05 and z1 - z0 < r0 - r1:
                out = Vector((0, 0, 1))  # a ledge or an annulus
            uvs = None
            if spans[i] == shaft_slot:
                assert z0 >= v0 - 1e-6, ("a shaft span starts below the strip", i, z0, v0)
                u_0, u_1 = circ * k / seg, circ * (k + 1) / seg
                uvs = [(u_0, z0 - v0), (u_1, z0 - v0), (u_1, z1 - v0), (u_0, z1 - v0)]
                uvs = [(uu * uv_per_m, vv * uv_per_m) for uu, vv in uvs]
            m.face(q, spans[i], out, uvs=uvs)
    c = m.bm.verts.new((cx, cy, rings[-1][1] - flue_drop))
    for k in range(seg):
        m.face([ring_v[-1][k], ring_v[-1][(k + 1) % seg], c], flue_slot, Z)
    loose = [v for ring in ring_v for v in ring if not v.link_faces]
    bmesh.ops.delete(m.bm, geom=loose, context="VERTS")


def pack_strip(bodies, lathes, shaft_slot, strip_u, uv_margin):
    """UV layout of a piece with a lathe: every face but the shaft's by smart project packed right of
    a strip of width strip_u; the shaft faces keep their analytic UVs in the strip (offset by a
    margin). Every LOD's shaft shares the strip, so only LOD0's is baked (the others sample it)."""
    for o in bodies:
        if not o.data.uv_layers:
            o.data.uv_layers.new(name="UVMap")
    keep = {}
    for o in lathes:
        me = o.data
        layer = me.uv_layers["UVMap"]
        mi = {i for i, mt in enumerate(me.materials) if mt.name == shaft_slot}
        keep[o.name] = {li: tuple(layer.data[li].uv) for p in me.polygons if p.material_index in mi for li in p.loop_indices}
    objs = bodies + lathes
    scene.select_only(objs)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in objs:
        me = o.data
        mi = {i for i, mt in enumerate(me.materials) if mt.name == shaft_slot}
        for p in me.polygons:
            p.select = p.material_index not in mi
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.uv.smart_project(angle_limit=1.152, island_margin=uv_margin, area_weight=0.2)
    # Pack only the projected islands (sync selection keeps the shaft faces out), then move them
    # right of the strip.
    bpy.context.scene.tool_settings.use_uv_select_sync = True
    bpy.ops.uv.pack_islands(rotate=True, margin=uv_margin)
    bpy.ops.object.mode_set(mode="OBJECT")
    for o in objs:
        me = o.data
        layer = me.uv_layers["UVMap"]
        mi = {i for i, mt in enumerate(me.materials) if mt.name == shaft_slot}
        for p in me.polygons:
            if p.material_index in mi:
                continue
            for li in p.loop_indices:
                u, v = layer.data[li].uv
                layer.data[li].uv = (strip_u + 0.01 + u * (1.0 - strip_u - 0.01), v)
        for li, (u, v) in keep.get(o.name, {}).items():
            layer.data[li].uv = (0.008 + u, 0.008 + v)
