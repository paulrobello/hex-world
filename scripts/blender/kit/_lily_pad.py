"""The water-lily pad shared by the lily clusters (`_water_props.build_lily`) and the spring pool
(`river_spring_center`): owner CUQ3 (2026-12-28), a pad that holds up from 1.7 m away. References:
assets-source/refs/water_props (ref-1: round pads with a narrow notch, a pale centre and a thin raised edge).

- LOD0 (`TRIS0` tris): a dished disc of SEG0 segments with one narrow notch, its rim lifted and rolled over into a
  skirt, and VEINS veins of 3 tris, raised VEIN_UP off the leaf. The skirt stops short of the water, 1 cm below the
  pad: a face that cuts the water draws a line of foam.
- LOD1 (SEG1 tris): the outline as a flat fan. LOD2 (2 tris): the square on it.

Colour is COLOR_0 over the slot colour `LILY`, a point attribute named PAINT: pale at the centre, darker outward, a
brownish edge, and a tone of its own per pad. COLOR_0 stays within [0, 1], so `LILY` is GAIN times the pads' mean
colour, which `level` holds on `MEAN`, the flat green the owner approved. A pad's variation comes from its own
generator, seeded by its place, so it never moves another item's seeded placement."""
import math
import random

import numpy as np

import _car

PAINT = "paint"
MEAN = (0.078, 0.147, 0.042)  # linear: the approved pads (#4f6b3a)
GAIN = 2.1
LILY = tuple(round(c * GAIN, 4) for c in MEAN)  # the manifest colour of every `river_lily` slot
SEG0, SEG1, VEINS = 13, 9, 7
TRIS0 = SEG0 * 5 + VEINS * 3
NOTCH = math.radians(44)
RIM_UP, SKIRT, VEIN_UP = 0.05, 0.005, 0.002  # RIM_UP is a share of the radius
CENTRE, MID, RIM, EDGE = (1.75, 1.6, 1.35), (1.12, 1.12, 1.0), (0.82, 0.86, 0.84), (0.62, 0.5, 0.42)
VEIN, VEIN_MID = (1.95, 1.8, 1.5), (1.62, 1.52, 1.3)


def layer(bm):
    """The colour layer of `bm`; add it before any vertex."""
    return bm.verts.layers.float_color.get(PAINT) or bm.verts.layers.float_color.new(PAINT)


def white(bm, first, share=1.0):
    """Vertices from index `first` on take `share` of their slot's own colour."""
    lay = layer(bm)
    bm.verts.ensure_lookup_table()
    for v in bm.verts[first:]:
        v[lay] = (share, share, share, 1.0)


def _tone(rnd):
    """One pad's tone: how light it is and how yellow."""
    light, warm = rnd.uniform(0.8, 1.22), rnd.uniform(-1.0, 1.0)
    return (light * (1.0 + 0.16 * warm), light * (1.0 + 0.03 * warm), light * (1.0 - 0.14 * warm))


def pad(bm, at, radius, rot, lod):
    """One pad at `at`, its notch where the old eight-cornered pad had it (`rot` + 315 degrees). Faces face up."""
    rnd = random.Random(f"{at[0]:.4f},{at[1]:.4f},{radius:.4f}")
    lay, tone = layer(bm), _tone(rnd)
    x, y, z = at
    start = rot + math.radians(315) + NOTCH / 2
    span = 2 * math.pi - NOTCH
    phase = rnd.uniform(0, 2 * math.pi)

    def vert(r, a, dz, col):
        v = bm.verts.new((x + r * math.cos(a), y + r * math.sin(a), z + dz))
        v[lay] = (*(min(c * t, GAIN) / GAIN for c, t in zip(col, tone)), 1.0)
        return v

    def face(vs):
        f = bm.faces.new(vs)
        f.smooth = True
        return f

    if lod == 2:
        ring = [vert(radius, rot + math.pi * k / 2, 0.0, (1.0, 1.0, 1.0)) for k in range(4)]
        return [face(ring[:3]), face((ring[0], ring[2], ring[3]))]
    n = SEG0 if lod == 0 else SEG1
    angle = [start + span * k / n for k in range(n + 1)]
    # The lobes beside the notch are rounded off, and a slow wave keeps the outline from being a drawn circle.
    out = [radius * (0.93 if k in (0, n) else 0.985 + 0.015 * math.sin(3 * a + phase)) for k, a in enumerate(angle)]
    centre = vert(0.0, 0.0, 0.0, CENTRE)
    if lod == 1:
        ring = [vert(r, a, 0.0, RIM) for r, a in zip(out, angle)]
        return [face((centre, ring[k], ring[k + 1])) for k in range(n)]
    lift = [radius * RIM_UP * (0.4 if k in (0, n) else 1.0 + 0.45 * math.sin(2 * a + phase)) for k, a in enumerate(angle)]
    mid = [vert(0.62 * r, a, 0.12 * up, MID) for r, a, up in zip(out, angle, lift)]
    rim = [vert(0.965 * r, a, up, RIM) for r, a, up in zip(out, angle, lift)]
    foot = [vert(r, a, -SKIRT, EDGE) for r, a in zip(out, angle)]
    faces = []
    for k in range(n):
        faces.append(face((centre, mid[k], mid[k + 1])))
        faces.append(face((mid[k], rim[k], rim[k + 1], mid[k + 1])))
        faces.append(face((rim[k], foot[k], foot[k + 1], rim[k + 1])))
    # Veins run along the ring edges, where the leaf's surface is exact: from the centre over the mid ring to the rim.
    for i in range(VEINS):
        k = 1 + round(i * (n - 2) / (VEINS - 1))
        a, r = angle[k], out[k]
        side = (-math.sin(a), math.cos(a))
        rows = []
        for q, half, col in ((0.08, 0.017, VEIN), (0.62, 0.011, VEIN_MID), (0.9, 0.0, RIM)):
            up = lift[k] * (0.12 * q / 0.62 if q <= 0.62 else 0.12 + 0.88 * (q - 0.62) / 0.345)
            row = []
            for s in ((-1, 1) if half else (0,)):
                v = vert(q * r, a, VEIN_UP + up, col)
                v.co.x += s * half * radius * side[0]
                v.co.y += s * half * radius * side[1]
                row.append(v)
            rows.append(row)
        faces.append(face((rows[0][0], rows[1][0], rows[1][1], rows[0][1])))
        faces.append(face((rows[1][0], rows[2][0], rows[1][1])))
    for f in faces:
        f.normal_update()
        if f.normal.z < 0:
            f.normal_flip()
    return faces


def level(o, slot, count=None):
    """Scales the COLOR_0 of `slot`'s first `count` vertices (all of them by default) so its area mean seen from above is MEAN over LILY, the approved green;
    returns the scale."""
    me = o.data
    me.calc_loop_triangles()
    idx = {i for i, m in enumerate(me.materials) if m.name == slot}
    col = me.color_attributes[PAINT].data
    total, area, own = np.zeros(3), 0.0, set()
    for t in me.loop_triangles:
        if t.material_index in idx and (count is None or max(t.vertices) < count):
            own.update(t.vertices)
            a = t.area * max(t.normal.z, 0.0)
            total += a * np.mean([col[v].color[:3] for v in t.vertices], axis=0)
            area += a
    if not own:
        return None
    k = np.array(MEAN) / np.array(LILY) / (total / area)
    for v in own:
        c = np.array(col[v].color[:3]) * k
        assert c.max() <= 1.03, f"{o.name}: a pad colour {c} is out of COLOR_0's range"
        col[v].color = (*np.minimum(c, 1.0), 1.0)
    me.color_attributes.active_color = me.color_attributes[PAINT]
    return [round(float(x), 4) for x in k]


def finish(glb):
    """COLOR_0 as FLOAT VEC4 in the exported GLB, as the kit's other vertex-coloured pieces."""
    _car.float_color0(glb)
