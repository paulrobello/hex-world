"""The town pavement: town_street_center (the straight road with a pavement on each side) and
town_town_edge (the overlay two neighbouring town tiles carry the pavements across their border with).
Contract: docs/kit/town-contract.md, "Street". The road is `_road.py`, unchanged.

Frame. Blender: the road along x, y across it, so runtime z = -y. The pavement at y > 0 is laid by `bands`;
the one at y < 0 is the same turned 180 degrees about z. So the piece looks the same turned by half a
turn, and one overlay, authored at edge 0 and turned 180 degrees for edge 3, continues the pavement it
meets at either end.

Paving. The `paving` set on UV0, in metres / (UV_TILES * TILE_M), with `tileUvScale` UV_TILES: it turns
with the tile. Within RUN of the border (the last two half tiles) the flags lie as the set holds them, u = x,
strip 0 toward +x and strip 1 toward -x, and the pavement's rounded end only cuts through them, so the
overlay shows the rest of the same stones. Between, the ranks of flags are shuffled (`shuffled`), each its
own UV island, which hides the set's 3.96 m repeat. A joint crosses the whole pavement at the border, so any
turn of the neighbour joins. LOD2 keeps plain runs.

The outer edging is a straight band, not a border that follows the rounded end: the end disappears between two
town tiles, and a curved band there would show on the joined pavement. The side walls take the
edging and the flags under it, folded over the arris.

UV0 also carries the masks: the road lies on its planar map (|v - 0.5| < 0.15, as every road piece),
the paving's tops in [0, 1/8) and its walls in [1/8, 1/4)."""
import math
import os
import pathlib
import random
import sys

import bpy
import numpy as np

from lib import bake, budgets, collider, export, geom, hexgeo, materials, scene, uv

import _road
from _town_paving import EDGING_W, FLAG_W, TILE_M, ranks

PAVING = "town_paving"
UV_TILES = 8  # manifest `tileUvScale`
A = hexgeo.APOTHEM
TOP, FOOT = _road.KERB_TOP, -0.32
Y0 = _road.ROAD_WIDTH / 2 + _road.KERB_W  # the kerb's back
Y1, Y2 = Y0 + FLAG_W, Y0 + FLAG_W + EDGING_W  # flags | edging | open side
R = 1.2
END_X = 13.0
CX, CY = END_X - R, Y2 - R
RUN = 5 * TILE_M / 2  # the flags lie unshuffled from here to the border
WET, SNOW = 0.3, 1.0  # as the asphalt and the kerb
assert abs(Y2 - 5.30) < 1e-9 and abs(CX - 11.8) < 1e-9 and abs(CY - 4.10) < 1e-9

_BREAK = math.asin((Y1 - CY) / R)  # where the edging's inner line meets the arc
ARC_FLAGS, ARC_EDGING = 5, 3  # arc segments either side of it
ANGLES = [_BREAK * i / ARC_FLAGS for i in range(ARC_FLAGS)] + \
         [_BREAK + (math.pi / 2 - _BREAK) * i / ARC_EDGING for i in range(ARC_EDGING + 1)]
ARC = [(CX + R * math.cos(a), CY + R * math.sin(a)) for a in ANGLES]  # from the end round to the side
ARC[0], ARC[ARC_FLAGS], ARC[-1] = (END_X, CY), (ARC[ARC_FLAGS][0], Y1), (CX, Y2)


class Tris:
    """Triangles as ((x, y, z), (u, v) in metres on the set) corners, each in a UV island."""

    def __init__(self):
        self.tris, self.islands = [], 0

    def poly(self, corners):
        """A polygon's triangulation whose thinnest triangle is the least thin (dynamic programming over
        its diagonals; corners may lie in a line, and the outline may be hollow)."""
        n = len(corners)
        best = {(i, i + 1): (math.inf, None) for i in range(n - 1)}
        for span in range(2, n):
            for i in range(n - span):
                k = i + span
                options = []
                for j in range(i + 1, k):
                    t = (corners[i], corners[j], corners[k])
                    low = 2 * self.area(t) / max(math.dist(t[x][0], t[x - 1][0]) for x in range(3))
                    options.append((min(low, best[i, j][0], best[j, k][0]), j))
                best[i, k] = max(options)
        assert best[0, n - 1][0] > 1e-3, ("no triangulation", corners)
        todo = [(0, n - 1)]
        while todo:
            i, k = todo.pop()
            j = best[i, k][1]
            if j is not None:
                self.tris.append(((corners[i], corners[j], corners[k]), self.islands))
                todo += [(i, j), (j, k)]

    @staticmethod
    def area(t):
        """Area with the sign of the first corner pair's winding against the face's outward side: tops
        up, walls away from the pavement (callers pass counter-clockwise corners seen from outside)."""
        a, b, c = (np.array(p[0]) for p in t)
        n = np.cross(b - a, c - a) / 2
        u = np.array([p[1] for p in t])
        s = (u[1][0] - u[0][0]) * (u[2][1] - u[0][1]) - (u[1][1] - u[0][1]) * (u[2][0] - u[0][0])
        return math.copysign(float(np.linalg.norm(n)), s)

    def island(self):
        self.islands += 1

    def turned(self):
        """This mesh and its copy turned 180 degrees about z."""
        out = Tris()
        k = self.islands + 1
        out.tris = self.tris + [(tuple(((-p[0], -p[1], p[2]), t) for p, t in c), i + k) for c, i in self.tris]
        out.islands = 2 * k
        return out

    def refine(self, count):
        """Splits the longest edge, in every triangle on it, until there are `count` triangles. The edges the
        overlay shares with the centre piece (the rounded end) and with its neighbour (the border) stay whole, and
        so do the triangles they are the longest side of: splitting only the other sides piles slivers up
        against the seam."""
        def key(p):
            return tuple(round(c, 5) for c in p[0])
        seam = {tuple(round(c, 5) for c in p) for p in ((END_X, Y0), *ARC)}

        def fixed(p, q):
            return all((abs(x), abs(y)) in seam for x, y, _ in (p, q)) or all(abs(abs(x) - A) < 1e-4 for x, _, _ in (p, q))
        while len(self.tris) < count:
            edges = {}
            for i, (c, _) in enumerate(self.tris):
                for e in range(3):
                    k = tuple(sorted((key(c[e]), key(c[(e + 1) % 3]))))
                    edges.setdefault(k, []).append((i, e))
            length = {k: round(math.dist(*k), 4) for k in edges}
            longest = [0.0] * len(self.tris)
            for k, v in edges.items():
                for i, _ in v:
                    longest[i] = max(longest[i], length[k])
            k = max((k for k, v in edges.items() if not fixed(*k) and all(length[k] >= longest[i] for i, _ in v)),
                    key=lambda k: (length[k], k))
            on = edges[k]
            new = []
            for i, e in on:
                c, isl = self.tris[i]
                p, q, r = c[e], c[(e + 1) % 3], c[(e + 2) % 3]
                m = tuple(tuple((a + b) / 2 for a, b in zip(p[j], q[j])) for j in (0, 1))
                new += [((p, m, r), isl), ((m, q, r), isl)]
            gone = {i for i, _ in on}
            self.tris = [t for i, t in enumerate(self.tris) if i not in gone] + new

    def obj(self, name, mat):
        index, verts, faces = {}, [], []
        for c, _ in self.tris:
            f = []
            for p, _ in c:
                k = tuple(round(x, 6) for x in p)
                if k not in index:
                    index[k] = len(verts)
                    verts.append(p)
                f.append(index[k])
            faces.append(f)
        me = bpy.data.meshes.new(name)
        me.from_pydata(verts, [], faces)
        layer = me.uv_layers.new(name="UVMap")
        for poly, (c, _) in zip(me.polygons, self.tris):
            for li, (_, t) in zip(poly.loop_indices, c):
                layer.data[li].uv = (t[0] / (UV_TILES * TILE_M), t[1] / (UV_TILES * TILE_M))
        me.materials.append(mat)
        me.update()
        return scene.link(bpy.data.objects.new(name, me))


# --- the paving --------------------------------------------------------------------------------------
def u_of(x):
    """u of the runs at the ends, kept positive: whole tiles added."""
    return x if x >= 0 else x + 4 * TILE_M


def top(x, y, sx, shift):
    """A corner of a top face in the plain runs. `sx` names the end the run belongs to (its strip)."""
    strip = 0 if sx > 0 else 1
    v = (y - Y0 + strip * FLAG_W) if shift == "flags" else (y - Y1 + 2 * FLAG_W)
    return (x, y, TOP), ((x if sx > 0 else x + 4 * TILE_M), v)


def wall(tm, pts, us):
    """Side wall under the top's outline `pts` (counter-clockwise seen from above), `us` along it."""
    v_top = 2 * FLAG_W + EDGING_W + TILE_M  # one band up: the walls have their own masks
    for (p, q), (u, w) in zip(zip(pts, pts[1:]), zip(us, us[1:])):
        depth = TOP - FOOT
        # Seen from outside, counter-clockwise along the outline is left to right.
        quad = [((*p, FOOT), (u, v_top - depth)), ((*q, FOOT), (w, v_top - depth)),
                ((*q, TOP), (w, v_top)), ((*p, TOP), (u, v_top))]
        flip = w < u
        for t in ((quad[0], quad[1], quad[2]), (quad[0], quad[2], quad[3])):
            assert flip or Tris.area(t) > 0, t
            tm.tris.append((t, tm.islands))


def end(tm, sx, x_in, cols=()):
    """The pavement from x_in to its rounded end at sx * END_X, y > 0; `cols` cut its edging across."""
    def f(x, y):
        return top(sx * x, y, sx, "flags")

    def e(x, y):
        return top(sx * x, y, sx, "edging")
    x_in = abs(x_in)
    order = (lambda c: c) if sx > 0 else (lambda c: c[::-1])
    tm.island()
    tm.poly(order([f(x_in, Y0), f(END_X, Y0), *(f(*p) for p in ARC[:ARC_FLAGS + 1]), *(f(x, Y1) for x in cols[::-1]), f(x_in, Y1)]))
    tm.island()
    xs = [x_in, *cols]
    for a, b in zip(xs, xs[1:]):
        tm.poly(order([e(a, Y1), e(b, Y1), e(b, Y2), e(a, Y2)]))
    tm.poly(order([e(xs[-1], Y1), *(e(*p) for p in ARC[ARC_FLAGS:]), *([] if cols else [e(x_in, Y2)])]))
    # The wall runs round the end: along the end face, the arc and the side, u by its length back from the side.
    pts = [(END_X, Y0), *ARC, *((x, Y2) for x in cols[-2::-1]), (x_in, Y2)]
    run = [x_in]
    for p, q in zip(pts[-1:0:-1], pts[-2::-1]):
        run.append(run[-1] + math.dist(p, q))
    us = [sx * r + (0 if sx > 0 else 8 * TILE_M) for r in run[::-1]]
    pts = [(sx * x, y) for x, y in pts]
    tm.island()
    wall(tm, *((pts, [-u + 8 * TILE_M for u in us]) if sx > 0 else (pts[::-1], [-u + 8 * TILE_M for u in us[::-1]])))


def shuffled():
    """The ranks between the two runs, x from -RUN to RUN: [(strip, u, width, turned)], 30 of them (every rank
    two or three times) in an order that keeps a rank away from its own repeats."""
    pool = [(s, u, w) for n in range(3) for s in (0, 1) for i, (u, w, _) in enumerate(ranks(s))
            if n < 2 or (i < 3) == (s == 0)]
    assert len(pool) == 30 and abs(sum(r[2] for r in pool) - 2 * RUN) < 1e-9, len(pool)
    best = None
    rng = random.Random(20261227)
    for _ in range(4000):
        order = pool[:]
        rng.shuffle(order)
        gap = min((j - i for i in range(30) for j in range(i + 1, 30) if order[i] == order[j]))
        if best is None or gap > best[0]:
            best = (gap, order)
    seen, out = {}, []
    for r in best[1]:
        seen[r] = seen.get(r, rng.randrange(2)) + 1
        out.append((*r, seen[r] % 2 == 0))
    print(f"town paving: a rank meets its repeat no nearer than {best[0]} ranks")
    return out


def pavement(lod):
    """The pavement at y > 0."""
    tm = Tris()
    if lod == 2:
        end(tm, 1, 0.0)
        end(tm, -1, 0.0)
        return tm
    cols = (10.55, 11.2, CX)
    end(tm, 1, RUN, cols)
    end(tm, -1, RUN, cols)
    xs, x = [-RUN], -RUN
    for strip, u, w, back in shuffled():
        v = strip * FLAG_W
        q = [((x, Y0), (u, v)), ((x + w, Y0), (u + w, v)), ((x + w, Y1), (u + w, v + FLAG_W)), ((x, Y1), (u, v + FLAG_W))]
        if back:
            q = [(p, (2 * u + w - t[0], 2 * v + FLAG_W - t[1])) for p, t in q]
        tm.island()
        tm.poly([((*p, TOP), t) for p, t in q])
        x += w
        xs.append(x)
    assert abs(x - RUN) < 1e-9
    xs[-1] = RUN
    # The edging runs on as the set holds it; its inner side carries the ranks' corners.
    def e(x, y):
        return (x, y, TOP), (x + 4 * TILE_M, y - Y1 + 2 * FLAG_W)
    tm.island()
    if lod == 0:
        for p, q in zip(xs, xs[1:]):
            tm.poly([e(p, Y1), e(q, Y1), e(q, Y2), e(p, Y2)])
        tm.island()
        wall(tm, [(x, Y2) for x in xs[::-1]], [4 * TILE_M - x for x in xs[::-1]])
        return tm
    outer = xs[::6]
    tm.poly([*(e(x, Y1) for x in xs), *(e(x, Y2) for x in outer[::-1])])
    tm.island()
    wall(tm, [(x, Y2) for x in outer[::-1]], [4 * TILE_M - x for x in outer[::-1]])
    return tm


def overlay(lod):
    """What the rounded ends leave out up to the border at x = A, on both sides of the road."""
    tm = Tris()
    for side in (1, -1):
        # At y < 0 this is the other pavement's end toward -x, turned.
        def f(x, y, s=side):
            return top(s * x, y, s, "flags")

        def e(x, y, s=side):
            return top(s * x, y, s, "edging")
        order = (lambda c: c) if side > 0 else (lambda c: c[::-1])
        part = Tris()
        mid = [] if lod == 2 else [12.87, 13.36]
        part.poly(order([f(END_X, Y0), f(A, Y0), f(A, Y1), *(f(x, Y1) for x in mid[::-1]),
                         *(f(*p) for p in ARC[ARC_FLAGS::-1])]))
        part.island()
        rim = ARC[ARC_FLAGS:]
        if lod == 2:
            xs = [A, CX]
            part.poly(order([e(*rim[0]), e(A, Y1), e(A, Y2), *(e(*p) for p in rim[:0:-1])]))
        else:  # columns: the edging is thin, and thinner still where the arc runs out into its side
            xs = [A, *mid[::-1], *(x for x, _ in rim)]
            for p, q in zip(xs[1:], xs):
                if p >= rim[0][0]:
                    part.poly(order([e(p, Y1), e(q, Y1), e(q, Y2), e(p, Y2)]))
            for (x, y), (x1, y1) in zip(rim, rim[1:]):
                part.poly(order([e(x, y), e(x, Y2), *([e(x1, Y2)] if y1 < Y2 else []), e(x1, y1)]))
        part.island()
        us = [8 * TILE_M - (side * x + (0 if side > 0 else 8 * TILE_M)) for x in xs]
        pts = [(side * x, Y2) for x in xs]
        wall(part, *((pts, us) if side > 0 else (pts[::-1], us[::-1])))
        base = tm.islands
        for c, i in part.tris:
            if side < 0:
                c = tuple(((-p[0], -p[1], p[2]), t) for p, t in c)
            tm.tris.append((c, base + i))
        tm.islands = base + part.islands + 1
    return tm


# --- checks ------------------------------------------------------------------------------------------
def sample(objs, x, y):
    """[(material, u, v)] of the paving tops over (x, y), u and v on the set (0..1)."""
    out = []
    for o in objs:
        me = o.data
        slot = me.materials.find(PAVING)
        layer = me.uv_layers["UVMap"].data
        for p in me.polygons:
            if p.material_index != slot or p.normal.z < 0.5:
                continue
            (ax, ay), (bx, by), (cx, cy) = (me.vertices[i].co[:2] for i in p.vertices)
            d = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(d) < 1e-12:
                raise AssertionError(f"{o.name}: a paving triangle without area at {(ax, ay)}")
            s = ((bx - x) * (cy - y) - (by - y) * (cx - x)) / d
            t = ((cx - x) * (ay - y) - (cy - y) * (ax - x)) / d
            if min(s, t, 1 - s - t) < 0:
                continue
            uvs = [layer[li].uv for li in p.loop_indices]
            u, v = (s * uvs[0][j] + t * uvs[1][j] + (1 - s - t) * uvs[2][j] for j in (0, 1))
            out.append((u * UV_TILES % 1.0, v * UV_TILES % 1.0))
    return out


def check_join(center, over):
    """The centre piece's paving and the overlay together are the plain run at every point of the last two
    half tiles, with one surface over each point: no gap, no overlap, no step in the pattern."""
    rng = random.Random(7)
    for sy in (1, -1):
        for _ in range(1500):
            x, y = rng.uniform(RUN + 0.01, A - 0.001), rng.uniform(Y0 + 0.001, Y2 - 0.001)
            got = sample([center, over], x, sy * y)
            assert len(got) == 1, (x, sy * y, got)
            want = top(sy * x, y, sy, "flags" if y < Y1 else "edging")[1]
            err = [abs((g - w / TILE_M + 0.5) % 1.0 - 0.5) for g, w in zip(got[0], want)]
            assert max(err) < 2e-4, (x, sy * y, got, want)
    print("town paving: centre and overlay join over 3000 points")


def check_mesh(o):
    """No sliver, and at the border only the section's own points."""
    me = o.data
    for p in me.polygons:
        c = [me.vertices[i].co for i in p.vertices]
        low = 2 * p.area / max((a - b).length for a, b in zip(c, c[1:] + c[:1]))
        assert low > 0.01, (o.name, "sliver", low, [tuple(v) for v in c])
    got = {(round(abs(v.co.y), 4), round(v.co.z, 4)) for v in me.vertices if abs(v.co.x) > A - 1e-3}
    want = {(round(y, 4), round(z, 4)) for y, z in ((Y0, TOP), (Y1, TOP), (Y2, TOP), (Y2, FOOT))}
    assert got in (set(), want), (o.name, sorted(got))


def write_masks(path, size, road_ao=None):
    """The road's masks as `_road.build_piece` writes them (or nothing), and the paving's rows: snow and wet as
    the kerb, AO 1 on the tops and falling down the walls into the grass."""
    c = (np.arange(size) + 0.5) / size
    _, vs = np.meshgrid(c, c)
    snow = np.full((size, size), SNOW, np.float32)
    wet = np.where(np.abs(vs - 0.5) * 2 * hexgeo.HEX_R <= _road.ROAD_WIDTH / 2 + _road.KERB_W, WET, 0.7)
    ao = np.ones((size, size), np.float32) if road_ao is None else road_ao.reshape(size, size).copy()
    pave = vs < 0.30
    wet[pave] = WET
    ao[pave] = 1.0
    depth = 2 * TILE_M - vs * UV_TILES * TILE_M
    walls = (vs >= 0.125) & (vs < 0.27)
    ao[walls] = (1.0 - 0.45 * np.clip((depth - 0.10) / 0.28, 0, 1))[walls]
    bake.make_masks(size, snow.ravel(), wet.astype(np.float32).ravel(), 0.0, None, str(path))
    _, px = bake.load_png(str(path))
    px[:, 3] = ao.ravel()
    bake.write_png(size, px, str(path))


def paving_material():
    return materials.pbr_material(PAVING, materials.srgb("#8b857c"), 0.86)


def finish(piece, root, lods):
    for o in lods:
        o.data.shade_smooth()
        o.data.set_sharp_from_angle(angle=math.radians(30.0))
        o.parent = root
    tris = [geom.tri_count(o) for o in lods]
    print(f"{piece}: tris per LOD {tris} ({tris[1] / tris[0]:.3f}, {tris[2] / tris[0]:.3f})")
    return tris


def center_lods(piece, tris0, road_segments, mats):
    beds, lods = [], []
    index = {n: i for i, n in enumerate(_road.SLOTS)}
    for i, n in enumerate(road_segments):
        name = f"{piece}_lod{i}"
        bed = _road.build(f"{name}_bed", -_road.CENTER_HALF, _road.CENTER_HALF, n, i,
                          lambda _i, t0, t1: index[_road.span_slot(t0, t1)])
        pt = _road.paint(f"{name}_paint", -_road.CENTER_HALF, _road.CENTER_HALF)
        for o, slots in ((bed, _road.SLOTS), (pt, (_road.PAINT,))):
            for s in slots:
                o.data.materials.append(mats[s])
            uv.planar_cap_uv(o)
        pave = pavement(i).turned()
        if i == 0:
            pave.refine(tris0 - geom.tri_count(bed) - geom.tri_count(pt))
        beds.append(bed)
        lods.append((bed, pt, pave.obj(f"{name}_pave", mats[PAVING])))
        check_mesh(lods[-1][2])
    return beds, lods


def overlay_lods(piece, counts, mat):
    lods = []
    for i, n in enumerate(counts):
        tm = overlay(i)
        tm.refine(n)
        lods.append(tm.obj(f"{piece}_lod{i}", mat))
        check_mesh(lods[-1])
    return lods


def out_dir():
    return pathlib.Path(sys.argv[sys.argv.index("--") + 1])


def build_center(piece, generator, tris0, road_segments):
    out, skip = out_dir(), os.environ.get("HEXW_SKIP_BAKE") == "1"
    scene.reset_scene(piece)
    root = scene.empty(piece)
    mats = {_road.ASPHALT: materials.pbr_material(_road.ASPHALT, materials.srgb("#3a3a3c"), 0.75),
            _road.VERGE_SLOT: materials.pbr_material(_road.VERGE_SLOT, materials.srgb("#4f7d32"), 0.9),
            _road.KERB: materials.pbr_material(_road.KERB, (*_road.KERB_COLOR, 1.0), 0.85),
            _road.PAINT: materials.pbr_material(_road.PAINT, materials.srgb("#e6e2d6"), 0.6),
            PAVING: paving_material()}
    beds, parts = center_lods(piece, tris0, road_segments, mats)
    for i, (_, _, pave) in enumerate(parts):
        over = overlay(i).obj("check_overlay", mats[PAVING])
        check_join(pave, over)
        bpy.data.objects.remove(over, do_unlink=True)
    bpy.context.view_layer.update()
    density = uv.measure_texel_density(parts[0][2], 1024 * UV_TILES)
    signature = bake.receiver_signature([beds[0]])
    size = _road.MASK_SIZE
    ao = None
    if not skip:
        # The road alone, as road_straight_center bakes it: the edge pieces go on with the same shade.
        bake.setup_cycles(samples=64)
        img = bake.new_image(f"{piece}.ao", size, non_color=True)
        bake.bake_to(beds[0], "AO", img, margin=12)
        tmp = bake.save_png(img, str(out / f"{piece}.ao.tmp.png"))
        ao = bake.load_png(tmp)[1][:, 0]
        os.remove(tmp)
    write_masks(out / f"{piece}.masks.png", size, ao)
    lods = [geom.join(list(p), f"{piece}_lod{i}") for i, p in enumerate(parts)]
    tris = finish(piece, root, lods)
    for o in lods:
        _road.verge_normals_up(o)
    budgets.check(tris, "center", piece)
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    for n, (sx, sy) in enumerate(((1, 1), (1, -1), (-1, 1), (-1, -1))):
        export.add_socket(f"anchor-prop-{n}", (sx * 6.4, sy * 3.62, TOP), root, kind="lamp", radius=0.18)
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature,
                           device=os.environ.get("HEXW_BAKE_DEVICE", "CPU"), samples=64, marginPx=12,
                           channels={"masks": {"size": size, "colorspace": "linear"}},
                           texelDensityPxPerM=density, profile=[list(p) for p in _road.PROFILE],
                           dashPeriodM=_road.DASH_PERIOD, pavement=measures(), skipped=skip)


def build_edge(piece, generator, counts):
    out = out_dir()
    scene.reset_scene(piece)
    root = scene.empty(piece)
    lods = overlay_lods(piece, counts, paving_material())
    signature = bake.receiver_signature([lods[0]])
    density = uv.measure_texel_density(lods[0], 1024 * UV_TILES)
    tris = finish(piece, root, lods)
    budgets.check(tris, "edge", piece)
    collider.collider_from(lods[2], "box", f"{piece}_collider").parent = root
    # Not a road lane: the road's own edge piece carries that, and the gate tells edge pieces apart by it.
    export.add_socket("socket-lane-0", (A, 0.0, 0.0), root, kind="pavement", edge=0, offset=0.0)
    size = 128
    write_masks(out / f"{piece}.masks.png", size)
    export.export_glb(root, str(out / f"{piece}.glb"))
    export.write_export_report(str(out / "export-report.json"), root, piece, generator)
    bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=signature, device="none", samples=0,
                           marginPx=0, channels={"masks": {"size": size, "colorspace": "linear"}},
                           texelDensityPxPerM=density, pavement=measures(), skipped=True,
                           reason="analytic masks: a flat overlay has no occlusion to bake")


def measures():
    return {"kerbBack": Y0, "edging": Y1, "side": Y2, "top": TOP, "foot": FOOT, "endX": END_X, "radius": R,
            "arc": [[round(c, 5) for c in p] for p in ARC], "tileM": TILE_M, "tileUvScale": UV_TILES,
            "plainRunFromX": RUN}
