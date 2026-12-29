"""Painted, lightly weathered walls for the white towers (owner CUQ4, 2026-12-28): `lighthouse`, `windmill` and
`windmill_b` had flat colour slots, blank from a walker's eye.

A round wall takes the `plaster` set on UV0 through the manifest's `tileUvScale` (TILES), as the factory's shaft
does: in world space the set would smear, since `kit_common.wesl` `tile_frame` turns its UV with the normal. The
faces of such a slot carry a chart: UVs in metres, u round the wall and v up it, laid at one exact scale in a
reserved block of the piece's atlas (`layout`). Every LOD shares a chart, so the masks there come from LOD0, which
has to be baked last (`bake_order`).

Weathering is COLOR_0 (`stain`: soft, seen in sun and shade) and a share of the baked occlusion in masks A
(`weather`: joints of the painted masonry, runs down from the top, splash at the foot; it only dims ambient light, so
it shows in shade). COLOR_0 costs no draw here: hex-play `play::coalesce` leaves a piece with a turning part alone."""
import math

import bpy
import numpy as np

import _car
from lib import scene, uv

SET_MEAN = (0.70267, 0.64532, 0.53891)  # the plaster albedo's linear mean
TILE_M = 2.0
TILES = 16.0  # the slots' tileUvScale: set repeats across UV0
UV_M = TILES * TILE_M  # metres across UV0
CHART = "chart"
PAINT = "paint"
PAD = 0.006
LEAD = 1.3  # metres: a coarse LOD's facet round azimuth 0 starts this far before it


def tint(colour):
    """The manifest colour that gives `colour` (linear) as the mean of a plaster slot."""
    return tuple(round(c / m, 4) for c, m in zip(colour, SET_MEAN))


def layers(bm):
    return bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap"), \
        bm.faces.layers.int.get(CHART) or bm.faces.layers.int.new(CHART)


def chart(bm, f, index, to_uv):
    """Puts face `f` on chart `index` (1 up); `to_uv(co)` gives metres."""
    uvl, lay = layers(bm)
    f[lay] = index
    for lp in f.loops:
        lp[uvl].uv = to_uv(lp.vert.co)


def turns(base_radius):
    """Whole set repeats round a wall, so its seam closes."""
    return round(2 * math.pi * base_radius / TILE_M)


def round_face(bm, f, index, base_radius, z0):
    """A face of a wall round the z axis: u the arc length at the base, stretched to whole repeats."""
    c = f.calc_center_median()
    mid = math.atan2(c.y, c.x) % (2 * math.pi)
    width = turns(base_radius) * TILE_M

    def to_uv(co):
        d = (math.atan2(co.y, co.x) - mid + math.pi) % (2 * math.pi) - math.pi
        return ((mid + d) / (2 * math.pi) * width, co.z - z0)
    chart(bm, f, index, to_uv)


def _project(objs, rect, margin):
    """Smart-projects the faces off every chart, packs them and fits them into `rect` (x0, y0, x1, y1)."""
    for o in bpy.context.scene.objects:
        if o.type == "MESH":
            o.select_set(False)
    scene.select_only(objs)
    bpy.context.scene.tool_settings.use_uv_select_sync = True
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.mode_set(mode="OBJECT")
    free = {}
    for o in objs:
        tag = o.data.attributes[CHART].data
        free[o.name] = [p.index for p in o.data.polygons if tag[p.index].value == 0]
        for i in free[o.name]:
            o.data.polygons[i].select = True
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.uv.smart_project(angle_limit=1.152, island_margin=margin, area_weight=0.2)
    bpy.ops.uv.pack_islands(rotate=True, margin=margin)
    bpy.ops.object.mode_set(mode="OBJECT")
    x0, y0, x1, y1 = rect
    for o in objs:
        data = o.data.uv_layers["UVMap"].data
        for i in free[o.name]:
            for li in o.data.polygons[i].loop_indices:
                u, v = data[li].uv
                data[li].uv = (x0 + u * (x1 - x0), y0 + v * (y1 - y0))


def layout(near, others, places, rects, margin):
    """Lays the atlas out: chart i's metres at `places[i]` (its lower-left corner on UV0), the other faces of the
    objects `near` in `rects[0]` and those of `others` in `rects[1]`."""
    for o in near + others:
        o.data.uv_layers.active = o.data.uv_layers["UVMap"]
    _project(near, rects[0], margin)
    _project(others, rects[1], margin)
    for o in near + others:
        me = o.data
        tag, data = me.attributes[CHART].data, me.uv_layers["UVMap"].data
        for p in me.polygons:
            i = tag[p.index].value
            if i:
                x, y = places[i]
                for li in p.loop_indices:
                    u, v = data[li].uv
                    data[li].uv = (x + u / UV_M, y + v / UV_M)
        me.attributes.remove(me.attributes[CHART])
        lo = np.array([d.uv[:] for d in me.uv_layers["UVMap"].data])
        assert lo.min() >= 0.0 and lo.max() <= 1.0, f"{o.name}: UV0 runs {lo.min(0)} to {lo.max(0)}"
    return {o.name: uv.measure_texel_density(o, 1024) for o in near + others}


def bake_order(bodies, parts):
    """LOD0 last: it owns the texels the LODs share."""
    return bodies[::-1] + parts


def _runs(u, seed, low, high, count):
    """A field in [0, 1] periodic in u (turns), of `count` waves between `low` and `high` per turn."""
    rnd = np.random.RandomState(seed)
    f = np.zeros_like(u)
    for _ in range(count):
        f += np.sin(2 * np.pi * (rnd.randint(low, high + 1) * u + rnd.rand()))
    return np.clip(0.5 + f / (2.2 * math.sqrt(count)), 0.0, 1.0)


def _smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def weather(px, size, place, width, height, z0, foot, sills=(), course=0.42, block=1.0, run=(1.5, 4.0),
            splash=(0.5, 1.1), lead=LEAD, seed=7):
    """Weathers masks A in the chart at `place` (`width` x `height` metres, its foot at z0, `lead` metres more before
    u = 0): the joints of the painted masonry (none with course 0), runs `run` metres down from the top and under
    each sill (azimuth in turns, z, half width in metres), and splash `splash` metres above `foot` (each a least
    length and what varies on top). Returns the pixels and the mean share taken."""
    img = px.reshape(size, size, 4).copy()
    x0, y0 = place
    ix = np.arange(max(int((x0 - lead / UV_M) * size) - 2, 0), min(int((x0 + width / UV_M) * size) + 3, size))
    iy = np.arange(max(int(y0 * size) - 2, 0), min(int((y0 + height / UV_M) * size) + 3, size))
    xs, ys = np.meshgrid(((ix + 0.5) / size - x0) * UV_M, ((iy + 0.5) / size - y0) * UV_M)
    u, z = xs / width, ys + z0
    top = z0 + height
    grime = np.zeros_like(u)
    if course:
        row = np.floor(ys / course)
        n = round(width / block)
        across = (u * n + 0.5 * (row % 2)) % 1.0
        dy = np.minimum(ys % course, course - ys % course)
        dx = np.minimum(across, 1 - across) * width / n
        joint = np.maximum(1 - dy / 0.035, 1 - dx / 0.035).clip(0, 1)
        tone = np.random.RandomState(seed + 5).rand(int(row.max()) + 2, n + 1)
        grime += 0.16 * joint + 0.05 * tone[row.astype(int), np.floor(u * n + 0.5 * (row % 2)).astype(int) % n]
    fine, broad = _runs(u, seed, 20, 70, 14), _runs(u, seed + 1, 2, 9, 5)
    streak = _smooth(fine, 0.45, 0.95) * (0.35 + 0.65 * broad)
    reach = run[0] + run[1] * _runs(u, seed + 2, 5, 30, 8)
    grime += 0.42 * streak * _smooth(z, top - reach, top)
    wave = foot + splash[0] + splash[1] * _runs(u, seed + 3, 3, 22, 9)
    grime += 0.34 * (1 - _smooth(z, foot, wave)) * (0.5 + 0.5 * fine)
    for at, sill, half in sills:
        off = ((u - at + 0.5) % 1.0 - 0.5) * width
        edge = np.exp(-(((np.abs(off) - half) / 0.07) ** 2)) + 0.35 * (np.abs(off) < half)
        grime += 0.4 * edge * np.clip(1 - (sill - z) / 1.6, 0, 1) * (z < sill)
    grime = np.clip(grime, 0.0, 0.6)
    img[np.ix_(iy, ix, [3])] *= (1.0 - grime)[:, :, None]
    return img.reshape(-1, 4).astype(np.float32), float(grime.mean())


def stain(o, slots, colour_at):
    """COLOR_0 source: `colour_at(co)` on the corners of `slots`' faces, white elsewhere."""
    me = o.data
    ca = me.color_attributes.new(PAINT, "FLOAT_COLOR", "CORNER")
    own = {i for i, m in enumerate(me.materials) if m.name in slots}
    for p in me.polygons:
        for li in p.loop_indices:
            co = me.vertices[me.loops[li].vertex_index].co
            c = colour_at(co) if p.material_index in own else (1.0, 1.0, 1.0)
            ca.data[li].color = (*c, 1.0)
    me.color_attributes.active_color = ca


def grime_colour(foot, top, reach=1.9):
    """The stain of a white wall: green-grey at `foot`, gone `reach` up, and a grey shade in the last metre under
    `top`, uneven round the wall."""
    def at(co):
        a = math.atan2(co.y, co.x)
        wob = 0.5 + 0.5 * math.sin(3 * a + 0.7) * math.sin(5 * a + 2.1)
        tone = 1 + 0.035 * math.sin(2 * a + 1.7 * co.z) * math.sin(3 * a - 0.9 * co.z + 1.0)
        low = max(0.0, 1 - (co.z - foot) / (reach * (0.7 + 0.6 * wob))) * (0.65 + 0.35 * wob)
        high = max(0.0, 1 - (top - co.z) / 1.2) * (0.4 + 0.6 * wob)
        return tuple(tone * (1 - g * low - 0.16 * high) for g in (0.27, 0.22, 0.32))
    return at


def finish(glb):
    """COLOR_0 as FLOAT VEC4 in the exported GLB."""
    _car.float_color0(glb)
