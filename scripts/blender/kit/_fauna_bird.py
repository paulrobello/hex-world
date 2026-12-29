"""Close-range geometry for the boid birds (bird_gull, bird_goldfinch, bird_starling), on top of
_fauna.py, which the fish share and which stays unedited (owner BDQ1 O1, 2026-12-28).

- `loft`: the body, with its own side count per station: round where the bird is wide, few sides at the
  bill and the tail.
- `wing`: an airfoil. The upper sheet is arched over a crest line and the lower sheet closes it along the
  same outline. The root edge is sunk into the body, and every wing vertex has U > 0 (`U_MIN` at the
  root), because the vertex shader poses only U > 0: a root left at U = 0 stayed out in the glide pose
  while the wing folded, and the strip between them sheared into a dark notch.
- `tail`: two sheets that meet at the tip.
- `legs`: short legs and webbed feet, TEXCOORD_1 (1, 1), a pair no wing (V 0) or tail (U 0) vertex has.
- `bake_ao`: the body and tail alone. The wings and legs move, so their shadow in the glide pose must
  not be baked where the perched bird shows it."""
import math

import bmesh
import bpy
import numpy as np

import _fauna as fa

U_MIN = 0.004
LEG = (1.0, 1.0)


def loft(b, stations, part, body_uv, mo_fn, cap_uv):
    """`_fauna.loft` with a side count per station: (f, half width, half height, centre z, sides), front
    to back, half width 0 a pole, even side counts. Vertex k sits at 2 pi k / sides from the dorsal line."""
    rings, uvs = [], {}
    for f, w, h, zc, n in stations:
        ring = []
        for k in range(n if w else 1):
            th = 2 * math.pi * k / n if w else 0.0
            p = (w * math.sin(th) if k not in (0, n // 2) else 0.0, f, zc + h * math.cos(th))
            ring.append(b.vert(p))
            uvs[p] = body_uv(f, fa.ellipse_arc(w, h, min(th, 2 * math.pi - th)) if w else 0.0)
        rings.append((ring, f, zc))
    uv = lambda p: uvs[p]  # noqa: E731
    for (a, fa_, za), (c, fc, zc) in zip(rings, rings[1:]):
        centre = (0.0, (fa_ + fc) / 2, (za + zc) / 2)
        if len(a) == 1 or len(c) == 1:
            pole, ring = (a[0], c) if len(a) == 1 else (c[0], a)
            for k in range(len(ring)):
                b.face([pole, ring[k], ring[(k + 1) % len(ring)]], part, uv, mo_fn, centre)
            continue
        # Stitched down each side from the dorsal line, so the two halves mirror.
        na, nc = len(a), len(c)
        for s in (1, -1):
            i = j = 0
            while i < na // 2 or j < nc // 2:
                if j == nc // 2 or (i < na // 2 and (i + 1) * nc <= (j + 1) * na):
                    b.face([a[s * i % na], a[s * (i + 1) % na], c[s * j % nc]], part, uv, mo_fn, centre)
                    i += 1
                else:
                    b.face([a[s * i % na], c[s * j % nc], c[s * (j + 1) % nc]], part, uv, mo_fn, centre)
                    j += 1
    last, f, zc = rings[-1]
    if len(last) > 1:
        b.face(last, part, cap_uv, mo_fn, (0.0, f + 0.01, zc))


def wing(b, side, stations, crest, parts, uv_fn, mo_fn, eps):
    """One wing. stations: (a, f_le, f_te, z_le, z_te, rise), root to tip; the crest stands `rise` over
    the chord line, `crest` of the chord back from the leading edge. crest None: two flat sheets, `eps`
    either side of the chord line, so they never share a plane.
    f_le == f_te closes the wing at a point. parts: (upper, lower); uv_fn(a, f, +1 upper | -1 lower)."""
    for sheet, part in zip((1, -1), parts):
        lift = 0.0 if crest is not None else sheet * eps
        rows = []
        for a, le, te, zl, zt, rise in stations:
            row = [(side * a, le, zl + lift)]
            if le != te:
                if sheet > 0 and crest is not None:
                    row.append((side * a, le + (te - le) * crest, zl + (zt - zl) * crest + rise))
                row.append((side * a, te, zt + lift))
            rows.append([b.vert(p) for p in row])
        for r, q in zip(rows, rows[1:]):
            for i in range(len(r) - 1):
                quad = [r[i], r[i + 1]] + (q[i:i + 2][::-1] if len(q) > 1 else q)
                mid = np.mean([p for _, p in quad], 0)
                b.face(quad, part, lambda p: uv_fn(abs(p[0]), p[1], sheet), mo_fn, tuple(mid - (0, 0, sheet * 0.05)))


def tail(b, outline, tip, tail_z, parts, uv_fn, mo_fn, eps):
    """The tail's two sheets, `eps` either side of its plane at the base and meeting at the tip, so no slit
    shows from behind. outline: (x, f); `tip`: every f at or under it is on the closed edge."""
    for sheet, part in zip((1, -1), parts):
        ring = [b.vert((x, f, tail_z(f) + (0.0 if f <= tip else sheet * eps))) for x, f in outline]
        mid = np.mean([p for _, p in ring], 0)
        b.face(ring, part, lambda p: uv_fn(p[0], p[1], sheet), mo_fn, tuple(mid - (0, 0, sheet * 0.05)))


def disc(d, r, texel):
    """Coverage of a painted disc of radius r at distance d: a soft edge one texel wide."""
    return np.clip((r - d) / texel + 0.5, 0.0, 1.0)


def legs(b, part, x0, f0, top, feet, radius, foot, slope, sides, uv0, scale):
    """Two legs at (+-x0, f0) from z `top` (inside the belly) to webbed feet. The perch point is z -feet
    under the pivot; the soles fall away from it by `slope` per metre, as a bollard's cap does. foot:
    (heel, toe, half spread) from the shin along f and x. uv0: the island's corner."""
    heel, toe, spread = foot
    for s in (1, -1):
        def ground(x, f):
            return -feet - slope * math.hypot(x, f)

        def uv(p, s=s):
            # The shin by height, the foot by its plan.
            return (uv0[0] + (p[1] - f0 + 0.04) * scale, uv0[1] + (p[2] + feet + 0.02 + (abs(p[0]) - x0) * 0.5) * scale)

        ankle = ground(s * x0, f0) + radius
        rings = [[b.vert((s * x0 + r * math.sin(2 * math.pi * k / sides), f0 + r * math.cos(2 * math.pi * k / sides), z))
                  for k in range(sides)] for z, r in ((top, radius * 1.15), (ankle, radius * 0.85))]
        axis = (s * x0, f0, (top + ankle) / 2)
        for k in range(sides):
            m = (k + 1) % sides
            b.face([rings[0][k], rings[0][m], rings[1][m], rings[1][k]], part, uv, lambda p: LEG, axis)
        plan = [(0.0, f0 - heel), (-spread, f0 + toe * 0.82), (0.0, f0 + toe), (spread, f0 + toe * 0.82)]
        sole = [b.vert((s * x0 + x, f, ground(s * x0 + x, f))) for x, f in plan]
        apex = b.vert((s * x0, f0 + radius * 0.5, ankle + radius * 0.9))
        under = (s * x0, f0 + toe * 0.3, -feet - 0.03)
        for i in range(4):
            b.face([apex, sole[i], sole[(i + 1) % 4]], part, uv, lambda p: LEG, under)


def bake_ao(keep):
    """A `_fauna.bake_ao` that bakes only the parts in `keep` (onto themselves) and leaves the rest open."""
    bake = fa.bake_ao

    def run(obj, size, out_dir, piece):
        body = obj.copy()
        body.data = obj.data.copy()
        bpy.context.scene.collection.objects.link(body)
        bm = bmesh.new()
        bm.from_mesh(body.data)
        lay = bm.faces.layers.int["part"]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[lay] not in keep], context="FACES")
        bm.to_mesh(body.data)
        bm.free()
        obj.hide_render = True
        ao = bake(body, size, out_dir, piece)
        obj.hide_render = False
        idx, _, part = fa.rasterize(obj, size)
        on = idx >= 0
        ao[on] = np.where(np.isin(part[idx[on]], keep), ao[on], 1.0)
        bpy.data.objects.remove(body)
        return ao

    return run

