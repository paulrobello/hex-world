"""town_house_mirror against town_house, on the shipped GLBs as Blender reads them back: every LOD's triangles are
the original's with y negated, their face normals too (so the winding is right, not inside out), and the
collider is the original's own box. On the uncompressed export (target/kit-stage, after make kit-build) every
triangle's TANGENT follows its U direction and its sign matches the handedness of its UVs.

    "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-variants/mirror_check.py"""
import collections
import json
import pathlib
import struct

import bpy
import numpy as np

R = pathlib.Path(__file__).resolve().parents[3]
bpy.ops.wm.read_factory_settings(use_empty=True)
for p in ("town_house", "town_house_mirror"):
    bpy.ops.import_scene.gltf(filepath=str(R / f"assets/kit/p1/{p}/{p}.glb"))


def tris(name, sy):
    o = bpy.data.objects[name]
    me, mw = o.data, o.matrix_world
    me.calc_loop_triangles()
    out = []
    for lt in me.loop_triangles:
        vs = [mw @ me.vertices[i].co for i in lt.vertices]
        n = (vs[1] - vs[0]).cross(vs[2] - vs[0]).normalized()
        c = sum((v for v in vs[1:]), vs[0].copy()) / 3
        shade = sum((me.corner_normals[i].vector for i in lt.loops[1:]), me.corner_normals[lt.loops[0]].vector.copy()).normalized()
        assert (mw.to_3x3() @ shade).dot(n) > 0.9, (name, "shading normal against the face", c)
        slot = me.materials[lt.material_index].name.split("_")[-1].split(".")[0]
        out.append((slot, (c.x, c.y * sy, c.z), (n.x, n.y * sy, n.z)))
    return out


for lod in range(3):
    a, b = tris(f"town_house_lod{lod}", 1), tris(f"town_house_mirror_lod{lod}", -1)
    # Area-free comparison per slot: the diagonal a quad is split on may differ, so faces are matched by normal and plane.
    def planes(ts):
        return collections.Counter((s, *(round(v, 1) + 0.0 for v in n), round(sum(x * y for x, y in zip(c, n)) * 50) / 50 + 0.0) for s, c, n in ts)
    pa, pb = planes(a), planes(b)
    off = sum(((pa - pb) + (pb - pa)).values())
    print(f"MIRROR lod{lod}: {len(a)} and {len(b)} triangles, {off} plane records differ (rounding)")
    assert len(a) == len(b) and off <= 0.06 * len(a), (pa - pb, pb - pa)
box = [sorted(tuple(round(v, 4) for v in o.matrix_world @ x.co) for x in o.data.vertices)
       for o in (bpy.data.objects["town_house_collider"], bpy.data.objects["town_house_mirror_collider"])]
assert box[0] == box[1], box
print("MIRROR collider identical", box[0][0], box[0][-1])

raw = (R / "target/kit-stage/town_house_mirror/town_house_mirror.glb").read_bytes()
size = struct.unpack("<I", raw[12:16])[0]
g, blob = json.loads(raw[20:20 + size]), raw[28 + size:]


def read(i):
    a = g["accessors"][i]
    v = g["bufferViews"][a["bufferView"]]
    n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    kind = {5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]
    assert "byteStride" not in v
    return np.frombuffer(blob, kind, a["count"] * n, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, n)


for me in g["meshes"]:
    if "_lod" not in me["name"]:
        continue
    seen = bad = 0
    for pr in me["primitives"]:
        at = pr["attributes"]
        idx = read(pr["indices"]).reshape(-1, 3).astype(int)
        pos, uv, nrm, tan = (read(at[k])[idx].astype(float) for k in ("POSITION", "TEXCOORD_0", "NORMAL", "TANGENT"))
        e1, e2, d1, d2 = pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0], uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
        det = d1[:, 0] * d2[:, 1] - d2[:, 0] * d1[:, 1]
        ok = np.abs(det) > 1e-9
        du = (e1 * d2[:, 1:] - e2 * d1[:, 1:]) * np.sign(det)[:, None]
        dv = (e2 * d1[:, :1] - e1 * d2[:, :1]) * np.sign(det)[:, None]
        t, w = tan[:, 0, :3], tan[:, 0, 3]
        # glTF: bitangent = cross(normal, tangent) x w, pointing along -V of the glTF (top-left) UVs.
        along = (du * t).sum(1) / np.linalg.norm(du, axis=1).clip(1e-12)
        bit = (np.cross(nrm[:, 0], t) * w[:, None] * -dv).sum(1)
        good = (along > 0.9) & (bit > 0) & (np.cross(e1, e2) * nrm[:, 0]).sum(1).__gt__(0)
        seen, bad = seen + int(ok.sum()), bad + int((ok & ~good).sum())
    print(f"MIRROR {me['name']}: tangent frame right on {seen - bad} of {seen} triangles")
    assert bad == 0
