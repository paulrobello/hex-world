"""Pose check of a person piece: `pose` is person_motion.wesl's `pose` in numpy, applied to the shipped
GLB's positions and normals with its bake report's pivots.

  blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/townsfolk/handback/pose_check.py -- \
      <piece> <dir with the GLB, PNGs and bake-report.json> <out dir> [check]

Prints the numeric checks (sole height, hem against thigh, arm against jacket, stretched edges) and, without
`check`, renders pose-side.jpg, pose-front.jpg, pose-back.jpg and pose-three.jpg: four phases of a walk."""
import json
import math
import pathlib
import sys

import numpy as np

STANCE, HEEL_Z, BALL_Z, HEEL_PITCH, TOE_PITCH, HEEL_ROLL, TOE_ROLL = 0.6, -0.06, 0.16, 0.3, 0.6, 0.1, 0.36
LIFT, DROP, BOB, ELBOW, ELBOW_SWING = 0.03, 0.028, 0.026, 0.28, 0.18
KNEE_BAND, ANKLE_BAND, ELBOW_BAND = 0.05, 0.025, 0.04
CYCLE, SWING = 1.2, 0.35
# Each piece's cycle (m) and arm swing (rad), as handed back for `person::RIGS`.
GAIT = {"person_cap": (1.2, 0.35), "person_scarf": (0.98, 0.28), "person_overcoat": (1.06, 0.26),
        "person_cardigan": (1.10, 0.33), "person_apron": (1.16, 0.32), "person_dungarees": (1.16, 0.36)}
HEM_KNEE = False   # True: the proposed hem of handback/hem-proposal.wesl
PHASES = (0.0, 0.125, 0.25, 0.375)
TAU = 2 * math.pi
# The palettes of person_motion.wesl.
UPPER = [(0.098, 0.047, 0.026), (0.035, 0.052, 0.105), (0.052, 0.078, 0.042), (0.075, 0.077, 0.082),
         (0.19, 0.125, 0.062), (0.12, 0.028, 0.03), (0.075, 0.14, 0.2), (0.24, 0.2, 0.135)]
LOWER = [(0.065, 0.083, 0.036), (0.075, 0.075, 0.078), (0.09, 0.058, 0.036), (0.03, 0.038, 0.062),
         (0.2, 0.15, 0.09), (0.035, 0.033, 0.034), (0.12, 0.105, 0.085), (0.07, 0.03, 0.026)]
# The colours nearest each figure of ref-1.
LOOK = {"person_cap": (0, 0), "person_scarf": (6, 1), "person_overcoat": (3, 5), "person_cardigan": (7, 2),
        "person_apron": (6, 5), "person_dungarees": (3, 3)}


def ss(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def turn(d, a):
    """(y, z) rows of d turned by a: +a takes a point below the pivot forward."""
    d = np.asarray(d, float)
    s, k = np.sin(a), np.cos(a)
    return np.stack([d[..., 1] * s + d[..., 0] * k, d[..., 1] * k - d[..., 0] * s], -1)


def pelvis(p, walk):
    return -walk * (DROP + BOB * math.cos(2 * TAU * (p - 0.05)))


def planted(p, z, ankle_y, walk):
    pitch = pivot = 0.0
    if p < HEEL_ROLL:
        pitch, pivot = HEEL_PITCH * walk * (1 - p / HEEL_ROLL), HEEL_Z
    elif p > TOE_ROLL:
        t = (p - TOE_ROLL) / (STANCE - TOE_ROLL)
        pitch, pivot = -TOE_PITCH * walk * t * t, BALL_Z
    a = np.array([0.0, z + pivot]) + turn([ankle_y, -pivot], pitch)
    return np.array([a[0], a[1], pitch])


def leg(p, walk, r, hip_y):
    reach = CYCLE * walk * STANCE
    if p < STANCE:
        foot = planted(p, reach * (0.5 - p / STANCE), r["ankleY"], walk)
    else:
        a, b = planted(STANCE, -reach / 2, r["ankleY"], walk), planted(0.0, reach / 2, r["ankleY"], walk)
        q = (p - STANCE) / (1 - STANCE)
        foot = a + (b - a) * q * q * (3 - 2 * q)
        foot[1] += -CYCLE * walk * (1 - STANCE) * q * (1 - q) * (1 - 2 * q)
        foot[0] += LIFT * walk * math.sin(math.pi * q)
    hip = np.array([hip_y, 0.0])
    l1, l2 = r["hipY"] - r["kneeY"], r["kneeY"] - r["ankleY"]
    d = foot[:2] - hip
    far = (l1 + l2) * 0.9995
    ln = np.linalg.norm(d)
    d = d * min(1.0, far / ln)
    s = min(ln, far)
    thigh = math.atan2(d[1], -d[0]) + math.acos(np.clip((l1 * l1 + s * s - l2 * l2) / (2 * l1 * s), -1, 1))
    knee = hip + turn([-l1, 0.0], thigh)
    ankle = hip + d
    k = ankle - knee
    return {"hip": hip, "knee": knee, "ankle": ankle, "thigh": thigh, "shin": math.atan2(k[1], -k[0]), "foot": foot[2]}


def pose(P, N, M, phase, r, walk=1.0):
    """P, N (n, 3) in the piece frame (+y up, +z forward), M (n, 2) TEXCOORD_1 -> posed P, N."""
    part = (np.clip(M[:, 1], 0, 0.999) * 8).astype(int)
    u, y = M[:, 0], P[:, 1]
    sink = pelvis(phase, walk)
    yz, n = P[:, 1:], N[:, 1:]
    up = np.array([sink, 0.0])
    q, qn = yz + up, n.copy()
    w = lambda x: x[:, None]  # noqa: E731
    for c in (2, 3):
        i = part == c
        g = leg((phase + (0.0 if c == 2 else 0.5)) % 1.0, walk, r, r["hipY"] + sink)
        shin = 1 - ss(r["kneeY"] - KNEE_BAND, r["kneeY"] + KNEE_BAND, y[i])
        foot = 1 - ss(r["ankleY"] - ANKLE_BAND, r["ankleY"] + ANKLE_BAND, y[i])
        ws = [1 - u[i], u[i] * (1 - shin), u[i] * (shin - shin * foot), u[i] * shin * foot]
        q[i] = (q[i] * w(ws[0]) + (g["hip"] + turn(yz[i] - [r["hipY"], 0], g["thigh"])) * w(ws[1])
                + (g["knee"] + turn(yz[i] - [r["kneeY"], 0], g["shin"])) * w(ws[2])
                + (g["ankle"] + turn(yz[i] - [r["ankleY"], 0], g["foot"])) * w(ws[3]))
        qn[i] = (n[i] * w(ws[0]) + turn(n[i], g["thigh"]) * w(ws[1]) + turn(n[i], g["shin"]) * w(ws[2])
                 + turn(n[i], g["foot"]) * w(ws[3]))
    for c in (4, 5):
        i = part == c
        s = math.cos(TAU * (phase + (0.5 if c == 4 else 0.0) - 0.03))
        a = SWING * walk * s
        b = a + walk * (ELBOW + ELBOW_SWING * s)
        sh, el = np.array([r["shoulderY"], r["shoulderZ"]]), np.array([r["elbowY"], r["shoulderZ"]])
        fore = 1 - ss(r["elbowY"] - ELBOW_BAND, r["elbowY"] + ELBOW_BAND, y[i])
        ws = [1 - u[i], u[i] * (1 - fore), u[i] * fore]
        joint = sh + turn(el - sh, a)
        q[i] = (q[i] * w(ws[0]) + (sh + turn(yz[i] - sh, a) + up) * w(ws[1]) + (joint + turn(yz[i] - el, b) + up) * w(ws[2]))
        qn[i] = n[i] * w(ws[0]) + turn(n[i], a) * w(ws[1]) + turn(n[i], b) * w(ws[2])
    i = part == 6
    hy = r["hipY"] + sink
    lt, rt = leg(phase, walk, r, hy)["thigh"], leg((phase + 0.5) % 1.0, walk, r, hy)["thigh"]
    if HEM_KNEE:
        def along(g):
            # The angle from the hip to the leg at the vertex's rest height: past the knee it follows the shin.
            d = np.maximum(r["kneeY"] - P[i, 1], 0)
            q_ = g["knee"] + turn(np.stack([-d, 0 * d], 1), g["shin"]) - g["hip"]
            return np.where(d > 0, np.arctan2(q_[:, 1], -q_[:, 0]), g["thigh"])
        fr_ = ss(-0.1, 0.1, P[i, 2])
        lt = lt * (1 - fr_) + along(leg(phase, walk, r, hy)) * fr_
        rt = rt * (1 - fr_) + along(leg((phase + 0.5) % 1.0, walk, r, hy)) * fr_
    side = rt + (lt - rt) * ss(-0.12, 0.12, P[i, 0])
    front = ss(-0.1, 0.1, P[i, 2])
    a = (np.minimum(side, 0) * (1 - front) + np.maximum(side, 0) * front) * u[i]
    q[i] = np.array([hy, 0.0]) + turn(yz[i] - [r["hipY"], 0], a)
    qn[i] = turn(n[i], a)
    out, on = np.column_stack([P[:, 0], q]), np.column_stack([N[:, 0], qn])
    return out, on / np.maximum(np.linalg.norm(on, axis=1, keepdims=True), 1e-9)


def read_lod(glb, name):
    data = pathlib.Path(glb).read_bytes()
    jl = int.from_bytes(data[12:16], "little")
    js, b = json.loads(data[20:20 + jl]), data[28 + jl:]

    def acc(i):
        a = js["accessors"][i]
        bv = js["bufferViews"][a["bufferView"]]
        nc = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        ty = {5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]
        return np.frombuffer(b, ty, a["count"] * nc, bv.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, nc)
    pr = next(m for m in js["meshes"] if m["name"] == name)["primitives"][0]
    at = pr["attributes"]
    return {"P": acc(at["POSITION"]).astype(float), "N": acc(at["NORMAL"]).astype(float), "uv": acc(at["TEXCOORD_0"]).astype(float),
            "M": acc(at["TEXCOORD_1"]).astype(float), "F": acc(pr["indices"]).reshape(-1, 3).astype(int)}


def checks(m, r, walk=1.0):
    """Worst cases over 32 phases."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    P, N, M, F = m["P"], m["N"], m["M"], m["F"]
    part = (M[:, 1] * 8).astype(int)
    fp = part[F]
    # A face belongs to the part of its heaviest vertex, so the U = 0 rings go with their limb.
    fpart = np.where((fp > 0).any(1), np.where(fp > 0, fp, 0).max(1), 0)
    E = np.unique(np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [0, 2]]]), 1), axis=0)
    L0 = np.linalg.norm(P[E[:, 0]] - P[E[:, 1]], axis=1)
    keep = L0 > 0.01
    shoe = np.isin(part, (2, 3)) & (P[:, 1] < 0.03)
    res = {"soleMin": 9, "soleMax": -9, "stretchMax": 0, "hemThroughThigh": 0, "legOutsideHem": 0, "armIntoJacket": 0}
    where = {}

    def worst(k, v, info, hi=True):
        if (v > res[k]) if hi else (v < res[k]):
            res[k], where[k] = float(v), info
    for ph in np.arange(32) / 32:
        Q, _ = pose(P, N, M, ph, r, walk)
        lo = Q[shoe, 1].min()
        worst("soleMin", lo, ph, False)
        worst("soleMax", lo, ph)
        s = np.linalg.norm(Q[E[:, 0]] - Q[E[:, 1]], axis=1)[keep] / L0[keep]
        j = int(s.argmax())
        worst("stretchMax", s[j], (ph, P[E[keep][j, 0]].round(3).tolist(), int(part[E[keep][j, 0]])))
        coat = np.isin(fpart, (0, 6)) & (P[F][:, :, 1].mean(1) < 1.30) & (np.abs(P[F][:, :, 0]).mean(1) > 0.0)
        tree = BVHTree.FromPolygons([Vector(v) for v in Q], [tuple(f) for f in F[coat]])
        thigh = np.isin(part, (2, 3)) & (P[:, 1] > 0.60) & (M[:, 0] > 0.3) & (np.abs(P[:, 0]) > 0.055)
        arm = np.isin(part, (4, 5)) & (M[:, 0] > 0.8)
        # A leg point that meets the garment from outside, looking back at the body, has come through it.
        # Linings face the legs, so only faces that look outward at rest count.
        C0 = P[F].mean(1)
        out_ = (np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]) * (C0 * [1, 0, 1])).sum(1) > 0
        hem = np.isin(fpart, (0, 6)) & (M[F][:, :, 0].max(1) > 0) & out_
        if (M[part == 6, 0] >= 0.99).any() and P[part == 6, 1].min() < r["hipY"] - 0.25:
            htree = BVHTree.FromPolygons([Vector(v) for v in Q], [tuple(f) for f in F[hem]])
            for v in np.nonzero(np.isin(part, (2, 3)))[0]:
                for d in (Vector((0, 0, 1)), Vector((0, 0, -1))):
                    hit = htree.ray_cast(Vector(Q[v]), d)
                    if hit[0] is not None and hit[1].dot(d) < 0:
                        back = htree.ray_cast(Vector(Q[v]), -d)
                        if back[0] is None or back[1].dot(-d) < 0:
                            worst("legOutsideHem", hit[3], (ph, P[v].round(3).tolist(), "back" if d.z > 0 else "front"))
        for k, sel in (("hemThroughThigh", thigh), ("armIntoJacket", arm)):
            for v in np.nonzero(sel)[0]:
                x = np.sign(P[v, 0])
                if k == "armIntoJacket":
                    # Distance the arm vertex lies inside the jacket's side wall, looking in from outside.
                    hit = tree.ray_cast(Vector((x * 1.0, Q[v, 1], Q[v, 2])), Vector((-x, 0, 0)))
                    if hit[0] is not None:
                        worst(k, abs(hit[0].x) - abs(Q[v, 0]), (ph, P[v].round(3).tolist()))
                else:
                    d = Vector((0, 0, 1)) if N[v, 2] > 0.6 else Vector((0, 0, -1)) if N[v, 2] < -0.6 else None
                    if d is None:
                        continue
                    hit = tree.ray_cast(Vector((Q[v, 0], Q[v, 1], d.z * 1.0)), -d)
                    if hit[0] is not None and np.sign(hit[0].z - (Q[v, 2] - d.z * 0.04)) == d.z:
                        worst(k, (Q[v, 2] - hit[0].z) * d.z, (ph, P[v].round(3).tolist(), "front" if d.z > 0 else "back"))
    return {k: round(v, 4) for k, v in res.items()}, where


# Rendering.

def material(piece, d, up, low):
    import bpy
    mat = bpy.data.materials.new(piece)
    nt = mat.node_tree
    p = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")

    def img(ch, non_color):
        im = bpy.data.images.load(str(pathlib.Path(d) / f"{piece}.{ch}.png"), check_existing=True)
        im.colorspace_settings.name = "Non-Color" if non_color else "sRGB"
        n = nt.nodes.new("ShaderNodeTexImage")
        n.image = im
        return n

    def sep(n):
        s = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(n.outputs[0], s.inputs[0])
        return s

    def mul(a, b, fac=None):
        n = nt.nodes.new("ShaderNodeMix")
        n.data_type, n.blend_type = "RGBA", "MULTIPLY"
        n.inputs["Factor"].default_value = 1.0
        if fac is not None:
            nt.links.new(fac, n.inputs["Factor"])
        nt.links.new(a, n.inputs[6])
        if isinstance(b, tuple):
            n.inputs[7].default_value = (*b, 1)
        else:
            nt.links.new(b, n.inputs[7])
        return n.outputs[2]
    alb, orm, msk, nrm = img("albedo", False), sep(img("orm", True)), sep(img("masks", True)), img("normal", True)
    c = mul(alb.outputs[0], tuple(2 * x for x in UPPER[up]), msk.outputs[2])
    c = mul(c, tuple(2 * x for x in LOWER[low]), orm.outputs[2])
    c = mul(c, orm.outputs[0])
    nt.links.new(c, p.inputs["Base Color"])
    nt.links.new(orm.outputs[1], p.inputs["Roughness"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nm.uv_map = "UVMap"
    nt.links.new(nrm.outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], p.inputs["Normal"])
    mat.use_backface_culling = True
    return mat


def add(m, mat, at=(0, 0), yaw=0.0, phase=None, rig=None, name="person"):
    """The mesh `m` (read_lod) at Blender (x, y), turned by yaw degrees, posed when phase is given."""
    import bpy
    P, N = (m["P"], m["N"]) if phase is None else pose(m["P"], m["N"], m["M"], phase, rig)
    bl = lambda a: np.column_stack([a[:, 0], -a[:, 2], a[:, 1]])  # noqa: E731
    me = bpy.data.meshes.new(name)
    me.from_pydata(bl(P).tolist(), [], m["F"].tolist())
    ul = me.uv_layers.new(name="UVMap")
    ul.data.foreach_set("uv", np.column_stack([m["uv"][m["F"].ravel(), 0], 1 - m["uv"][m["F"].ravel(), 1]]).ravel())
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.materials.append(mat)
    me.update()
    me.normals_split_custom_set_from_vertices(bl(N).tolist())
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    ob.location = (at[0], at[1], 0)
    ob.rotation_euler = (0, 0, math.radians(yaw))
    return ob


def stage(res):
    """An empty scene with the references' soft studio light on a grey floor. Returns (scene, camera)."""
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 32
    s.render.resolution_x, s.render.resolution_y = res
    s.render.image_settings.file_format = "JPEG"
    s.render.image_settings.quality = 90
    s.view_settings.view_transform = "Standard"
    s.world = bpy.data.worlds.new("w")
    bg = next(n for n in s.world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value, bg.inputs[1].default_value = (0.42, 0.43, 0.45, 1), 0.75
    for rot, e, ang in (((48, 0, 38), 2.6, 12), ((62, 0, -65), 0.7, 40)):
        l = bpy.data.lights.new("sun", "SUN")
        l.energy, l.angle = e, math.radians(ang)
        o = bpy.data.objects.new("sun", l)
        o.rotation_euler = [math.radians(a) for a in rot]
        s.collection.objects.link(o)
    me = bpy.data.meshes.new("floor")
    me.from_pydata([(-30, -30, 0), (30, -30, 0), (30, 30, 0), (-30, 30, 0)], [], [(0, 1, 2, 3)])
    fm = bpy.data.materials.new("floor")
    next(n for n in fm.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (0.30, 0.30, 0.31, 1)
    me.materials.append(fm)
    s.collection.objects.link(bpy.data.objects.new("floor", me))
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    s.collection.objects.link(cam)
    s.camera = cam
    cam.data.sensor_fit = "VERTICAL"
    return s, cam


def shoot(s, cam, eye, at, path, fov=None, ortho=None):
    import bpy
    from mathutils import Vector
    d = Vector(at) - Vector(eye)
    cam.location, cam.rotation_euler = eye, d.to_track_quat("-Z", "Y").to_euler()
    cam.data.type = "ORTHO" if ortho else "PERSP"
    if ortho:
        cam.data.ortho_scale = ortho
    else:
        cam.data.angle = math.radians(fov)
    s.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def main():
    global CYCLE, SWING
    piece, d, out, *rest = sys.argv[sys.argv.index("--") + 1:]
    CYCLE, SWING = GAIT[piece]
    d, out = pathlib.Path(d), pathlib.Path(out)
    rep = d / "bake-report.json"
    rep = rep if rep.exists() else pathlib.Path("assets-source/kit") / piece / "bake-report.json"
    rig = json.loads(rep.read_text())["person"]
    m = read_lod(d / f"{piece}.glb", f"{piece}_lod0")
    print("pose check", *checks(m, rig))
    # Coarse hems fail where LOD0 is clean, so every LOD is checked, also half way into the walk.
    for lod in range(3):
        for walk in (1.0, 0.5):
            res, where = checks(read_lod(d / f"{piece}.glb", f"{piece}_lod{lod}"), rig, walk)
            print(f"lod{lod} walk {walk}", res, where.get("legOutsideHem", ""))
    if rest and rest[0] == "check":
        return
    for view, yaw in (("side", -90), ("front", 0), ("back", 180), ("three", -40)):
        s, cam = stage((2000, 1000))
        mat = material(piece, d, *LOOK[piece])
        for i, ph in enumerate(PHASES):
            add(m, mat, ((i - 1.5) * 1.05, 0), yaw, ph, rig)
        shoot(s, cam, (0, -9, 1.0), (0, 0, 0.90), out / f"pose-{view}.jpg", ortho=2.1)


if __name__ == "__main__":
    main()
