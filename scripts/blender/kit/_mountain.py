"""_mountain: the family file of the snow-capped granite mountain, the second 7-cell mega tile (P6, owner
PQ17 O1 2026-12-21, refs approved: assets-source/refs/mountain/ref-1.jpg the bare granite, three long
ridges and scree fans, ref-2.jpg the permanent old-snow cap, ref-3.jpg a second, lower view of it).

One tall granite mountain about 60 m high over the centre hex: a sharp summit, three long knife-edged
ridges running down from it, steep faces of weathered pale granite between them cut by gullies whose
scree fans spill onto the grass, a permanent cap of old snow lying in the gullies and on the ledges of
the upper third with the bare rock showing through on the ridges and steep faces, and grassy lower
slopes spread across the six ring cells that ease flat to the 18-edge rim. Spruce on the lower slopes
are runtime scatter (owner rule: never baked), as on the massif.

The pipeline is massif_granite's (`_massif.build`), driven as `_hills.py` and `_crater.py` drive it:
`_massif` reads its landform and geometry through module globals at call time, so `configure` points
them at this file's mountain. The footprint geometry (the flower outline, `outline_dist`, the ring and
the anchors) is the massif's own, unchanged. The granite is the approved massif granite
(`_massif.granite_shader` through `_hills.granite_shader`, its moss band moved to this rock's foot),
with the snow cap mixed in over it (`snow_shader`). Neither `_massif.py` nor `_hills.py` is edited.

The snow cap: a point attribute `snowcap` on the rock's high poly (`snow_field`: the upper third, on
up-facing ledges and in the gullies, broken by noise, never on the steep faces and ridges) drives the
shader's colour (the kit shader's lying-snow white, so winter cover lays the same white over it) and
roughness (0.55, the lying snow's), so the bake carries the cap in every season. After the build the
masks map takes R = 1 (full snow capacity) and G = 0.05 (snow does not darken in rain) on the texels
the bake whitened (`dress_masks`).

Kind hero (LOD0 <= 12,000 tris), KTX2 class hero, pack hero, as the massif."""
import math
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import _hills
import _massif as M

fbm, sstep, smax = M.fbm, M.sstep, M.smax

PIECE = "mountain"

# --- the form (Blender XY, metres; the summit at (SX, SY)) ---------------------------------------
SX, SY = -0.8, 0.6
SUMMIT_H = 60.0
# The summit cone: height, foot radius, profile power (> 1: concave faces, steepest at the top).
CONE_R, CONE_P = 26.0, 1.6
# The three long ridges (ref-1): (bearing deg from the summit, length m to where the crest sinks under
# the grass, crest profile power, side slope across the crest). The crest runs from the summit down;
# its sides fall away at the side slope, so it stands as an arete over the faces between.
RIDGES = ((-98.0, 30.0, 1.25, 2.3), (24.0, 32.0, 1.3, 2.4), (146.0, 29.0, 1.2, 2.2))
# Gullies between the ridges (bearing deg, half angle deg of the scree fan, fan length m, cut weight):
# one couloir halfway between each pair of ridges (ref-1 and ref-2 show three faces, no minor bays).
GULLIES = ((-37.0, 15.0, 15.0, 1.0), (85.0, 15.0, 16.0, 1.0), (-155.0, 15.0, 15.0, 1.0))
CLEFT_DEPTH, CLEFT_SIGMA = 0.55, 0.34  # share of the rock's rise over the grass a gully cuts, its width (rad)
# Grass: massif's slopes (height A_G at R_IN from the summit, falling to 0 at R_OUT) and flank.
A_G, R_IN, R_OUT, P_G = 14.0, 9.0, 34.0, 1.5
FLANK = (8.5, 15.0, 4.0, 32.0)  # FLANK_H, FLANK_D, FLANK_H2, FLANK_D2
# Snow (ref-2): on the ledges from SNOW_Z (m), fading in over SNOW_FADE; down the couloirs from
# CHUTE_Z. The cone is concave, so its upper third by height is a small area round the summit: the
# couloirs carry the cap down past mid-height, as ref-2's do. Owner MQ5 O2 (2026-12-22) widened the
# cap toward ref-2 (snow on about 7% of the exposed high-poly rock before, 25-30% after).
SNOW_Z, SNOW_FADE, CHUTE_Z = 27.0, 6.0, 8.0
# smoothstep bands of `snow_field`: the ledge's smooth-mass normal z (the upper faces sit at
# 0.21-0.35), the couloir's gully weight, the patch noise (lower: more of the field lies), the rock
# ribs left bare in the couloirs (lower: fewer).
LEDGE_NZ, CHUTE_GULLY, PATCH, STREAK = (0.24, 0.34), (0.15, 0.45), (0.28, 0.44), (0.16, 0.36)

FORM = dict(KIND="hero", ATLAS=2048, NORMAL_SIZE=2048, ORM_SIZE=512, MASK_SIZE=1024, SAMPLES=32, MARGIN=8,
            APRON_R=38.0, FAN_T=0.9, SPACING=((1.0, 1.4, 2.0, 2.8), (1.5, 2.1, 3.0, 4.2), (4.2, 5.6, 7.6, None)),
            FAN_STEP=(1.5, 2.3, 5.0), ROCK_TRIS=(7600, 2800, 330), VOX=0.3, VX=(-33.0, 33.0, -2.0, 64.0),
            BURY=3.0, SMOOTH_ITER=7, SLAB=(5.0, 0.42, 0.35, 4.0), DIL_CARVE=(1.0, 1.3), JOINT=((0.12, 0.28), 0.55),
            CAGE=(0.18, 0.36, 1.2), SCREE_CAGE=(1.0, 2.0), ROCK2_CAGE=(1.0, 2.6), MOSS=(19.0, 11.0), GRAIN=1.0)


def _bearing(x, y):
    return np.arctan2(np.asarray(y, float) - SY, np.asarray(x, float) - SX)


def gully_field(x, y):
    """The gullies' weight (0-1) round the summit: a Gaussian across each gully's bearing."""
    th = _bearing(x, y)
    out = np.zeros(np.shape(th))
    for ang, _half, _length, w in GULLIES:
        dth = np.angle(np.exp(1j * (th - math.radians(ang))))
        out = np.maximum(out, w * np.exp(-(dth / CLEFT_SIGMA) ** 2))
    return out


def mountain_mass(x, y):
    """The rock's top (absolute): the summit cone cut along the gullies and the three ridges' aretes,
    smooth-maxed over a mass 6 m under the grass. Where it falls under the grass the
    rock is buried."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    g = M.slope_h(x, y)
    m = g - 6.0
    rs = np.hypot(x - SX, y - SY)
    th = _bearing(x, y)
    wob = 1.0 + 0.16 * (fbm(np.cos(th) * 2.6, np.sin(th) * 2.6, 1.0, 3, 5) - 0.5)
    d = (np.sqrt(rs * rs + 1.0) - 1.0) * wob
    cone = SUMMIT_H * np.clip(1.0 - d / CONE_R, 0.0, 1.0) ** CONE_P - 3.0 * np.maximum(d - CONE_R, 0.0)
    # Low buttresses on the faces (ridged noise), fading out at the summit so it stays sharp: kept
    # well under the couloirs' depth so the three faces read as faces, not lobes.
    cone = cone - 1.5 * (1.0 - M.ridged(x, y, 14.0, 3, 23)) * sstep(1.0, 8.0, rs)
    keep = 1.0 - CLEFT_DEPTH * gully_field(x, y) * sstep(2.0, 12.0, rs)
    m = smax(m, np.where(cone > g, g + (cone - g) * keep, cone), 1.5)
    for ang, length, p, side in RIDGES:
        a = math.radians(ang)
        ux, uy = math.cos(a), math.sin(a)
        u = (x - SX) * ux + (y - SY) * uy
        v = -(x - SX) * uy + (y - SY) * ux
        # The crest wanders across its bearing, more toward its foot.
        v = v - 1.6 * (fbm(u * 0.12 + ang, 0.0 * u, 1.0, 2, 41) - 0.5) * np.clip(u / length, 0.0, 1.0)
        uc = np.clip(u / length, 0.0, 1.0)
        crest = SUMMIT_H * (1.0 - uc) ** p - 0.5
        # A rounded knife edge (0.6 m) falling at `side` across it; behind the summit it sinks fast.
        crest = crest - side * (np.sqrt(v * v + 0.36) - 0.6) - 4.0 * np.maximum(-u, 0.0) \
            - 3.0 * np.maximum(u - length, 0.0)
        m = smax(m, crest, 1.2)
    return m


def fan_apexes():
    """Each gully fan's apex: the rock foot along its ray from the summit (where the mass first drops
    under the grass plus 0.5 m), a metre back up the gully."""
    out = []
    for ang, half, length, _w in GULLIES:
        a = math.radians(ang)
        r0 = 4.0
        while r0 < 38.0:
            p = (np.array([SX + r0 * math.cos(a)]), np.array([SY + r0 * math.sin(a)]))
            if M.mass(*p)[0] < M.grass_h(*p)[0] + 0.5:
                break
            r0 += 0.25
        assert r0 < 38.0, f"{PIECE}: gully {ang} never meets the grass"
        out.append((a, SX + (r0 - 1.0) * math.cos(a), SY + (r0 - 1.0) * math.sin(a), math.radians(half), length))
    return out


# --- the snow cap -----------------------------------------------------------------------------

def snow_field(co, nr):
    """The permanent snow (0-1) at points `co` with normals `nr` (Blender frame): the upper third
    (above SNOW_Z, fading in over SNOW_FADE, its edge broken by noise), lying where the surface faces
    up (the ledges) and in the gullies (a little steeper there), broken into patches, and gone from
    the steep faces and the ridge crests."""
    x, y, z = co[:, 0], co[:, 1], co[:, 2]
    # The slope of the smooth mass, not the carved facets' normals: the facets are steep almost
    # everywhere and would scatter the cap into specks. The facets only break its edge (`facet`).
    gx, gy = M._mass_grad(x, y)
    nz = 1.0 / np.sqrt(1.0 + gx * gx + gy * gy)
    facet = 0.8 + 0.2 * sstep(0.0, 0.4, nr[:, 2])
    edge = 5.0 * (fbm(x, y, 6.0, 3, 131) - 0.5) + 3.0 * (M.tri_noise(co, 2.5, 137) - 0.5)
    high = sstep(SNOW_Z, SNOW_Z + SNOW_FADE, z + edge)
    low = sstep(CHUTE_Z, CHUTE_Z + SNOW_FADE, z + edge)
    gully = gully_field(x, y)
    # The upper third is steep (smooth normal z about 0.3 on the faces, 0.2-0.35 in the gullies), so
    # the cap lies on whatever is less steep than the faces around it (ledges, nz past 0.3) and fills
    # the couloirs (ref-2), not on up-facing ground alone as the runtime cover does.
    ledge = sstep(*LEDGE_NZ, nz)
    chute = sstep(*CHUTE_GULLY, gully) * sstep(0.04, 0.14, nz)
    ridge = np.zeros(len(co))
    for ang, _length, _p, _side in RIDGES:
        a = math.radians(ang)
        v = -(x - SX) * math.sin(a) + (y - SY) * math.cos(a)
        u = (x - SX) * math.cos(a) + (y - SY) * math.sin(a)
        ridge = np.maximum(ridge, (u > 0.0) * (1.0 - sstep(0.6, 2.0, np.abs(v))))
    patch = sstep(*PATCH, fbm(x, y, 3.5, 3, 139) + 0.25 * (M.tri_noise(co, 1.2, 141) - 0.5))
    streak = sstep(*STREAK, fbm(x * 0.6, y * 0.6, 2.2, 3, 143))  # rock ribs showing through the couloir
    s = np.clip(high * ledge + low * chute * streak, 0.0, 1.0) * patch * facet * (1.0 - 0.7 * ridge)
    # A hard edge (old snow lies in sheets): a part-covered texel would bake a grey that reads as
    # neither snow nor rock.
    return sstep(0.3, 0.5, s).astype(np.float32)


_ORIG = {"rock_high": M.rock_high}


def rock_high(mat):
    """The massif's high poly, plus the point attribute `snowcap` (`snow_field`) the shader reads."""
    obj = _ORIG["rock_high"](mat)
    me = obj.data
    co, nr = M._vertex_arrays(me)
    s = snow_field(co, nr)
    a = me.attributes.new("snowcap", "FLOAT", "POINT")
    a.data.foreach_set("value", s)
    exposed = co[:, 2] > M.height(co[:, 0], co[:, 1]) - 0.3
    print(f"{PIECE}: snow cap on {float((s > 0.5).mean()):.3f} of the high poly's vertices, "
          f"{float((s[exposed] > 0.5).mean()):.3f} of those above the grass")
    return obj


# The kit shader's lying-snow colour (kit_material.wesl: linear (0.90, 0.92, 0.95)) and roughness, so
# the season's cover over the cap changes nothing there.
SNOW_RGB, SNOW_ROUGH = (0.90, 0.92, 0.95, 1.0), 0.55
# Where the lichen gives way to bare granite (m over the cap's base).
LICHEN_Z, LICHEN_FADE = 22.0, 12.0


def snow_shader(name):
    """`_hills.granite_shader` (the massif granite, moss moved to this rock's foot) with the snow cap
    mixed over its colour and roughness by the `snowcap` attribute (0 where a mesh lacks it)."""
    m = _hills.granite_shader(name)
    nt = m.node_tree
    N, L = nt.nodes, nt.links
    bsdf = next(n for n in N if n.type == "BSDF_PRINCIPLED")
    # Bare pale granite higher up (ref-1): the lichen and moss colour fades toward the rock's own grey
    # from LICHEN_Z up, over LICHEN_FADE (a saturation cut on the helper's colour, its nodes untouched).
    src = bsdf.inputs["Base Color"].links[0].from_socket
    tc = N.new("ShaderNodeTexCoord")
    oz = N.new("ShaderNodeSeparateXYZ")
    L.new(tc.outputs["Object"], oz.inputs[0])
    up = N.new("ShaderNodeMapRange")
    up.inputs["From Min"].default_value, up.inputs["From Max"].default_value = LICHEN_Z, LICHEN_Z + LICHEN_FADE
    up.inputs["To Min"].default_value, up.inputs["To Max"].default_value = 1.0, 0.2
    L.new(oz.outputs["Z"], up.inputs["Value"])
    hsv = N.new("ShaderNodeHueSaturation")
    L.new(src, hsv.inputs["Color"])
    L.new(up.outputs["Result"], hsv.inputs["Saturation"])
    L.new(hsv.outputs["Color"], bsdf.inputs["Base Color"])
    att = N.new("ShaderNodeAttribute")
    att.attribute_name = "snowcap"
    for inp, snow in (("Base Color", SNOW_RGB), ("Roughness", SNOW_ROUGH)):
        src = bsdf.inputs[inp].links[0].from_socket
        mix = N.new("ShaderNodeMix")
        mix.data_type = "RGBA" if inp == "Base Color" else "FLOAT"
        ins = {s.identifier: s for s in mix.inputs}
        L.new(att.outputs["Fac"], ins["Factor_Float"])
        key = "_Color" if inp == "Base Color" else "_Float"
        L.new(src, ins["A" + key])
        ins["B" + key].default_value = snow
        out = next(s for s in mix.outputs if s.identifier == "Result" + key)
        L.new(out, bsdf.inputs[inp])
    return m


def dress_masks(out):
    """The masks map's snow capacity (R) to 1 and porosity (G) to 0.05 on the texels the bake whitened
    (the cap), weighted by how white the baked albedo is there; nothing else changes. Returns the
    share of masks texels it raised."""
    from lib import bake
    import _rock
    out = pathlib.Path(out)
    size, alb = bake.load_png(out / f"{PIECE}.albedo.png")
    ms, masks = bake.load_png(out / f"{PIECE}.masks.png")
    small = _rock._downsample(alb, size, ms)
    w = sstep(0.86, 0.93, small[:, :3].min(axis=1)) * (small[:, 2] >= small[:, 0] - 0.01)
    masks[:, 0] = np.maximum(masks[:, 0], w)
    masks[:, 1] = masks[:, 1] + (0.05 - masks[:, 1]) * w
    bake.write_png(ms, masks, str(out / f"{PIECE}.masks.png"))
    return float((w > 0.5).mean())


# --- wiring --------------------------------------------------------------------------------------

def configure():
    """Point `_massif`'s globals at the mountain (the footprint geometry stays the massif's)."""
    F = FORM
    _hills.F.clear()
    _hills.F.update(MOSS=F["MOSS"], GRAIN=F["GRAIN"])
    M.PIECE = PIECE
    M.SCREE = "unique"
    for k in ("KIND", "ATLAS", "NORMAL_SIZE", "ORM_SIZE", "MASK_SIZE", "SAMPLES", "MARGIN", "APRON_R",
              "FAN_T", "SPACING", "FAN_STEP", "ROCK_TRIS", "VOX", "BURY", "SMOOTH_ITER"):
        setattr(M, k, F[k])
    M.SX, M.SY, M.SUMMIT_H = SX, SY, SUMMIT_H
    M.CAGE, M.MAX_RAY, M.AO_DIST = F["CAGE"]
    M.SCREE_CAGE, M.ROCK2_CAGE = F["SCREE_CAGE"], F["ROCK2_CAGE"]
    M.VX0, M.VX1, M.VZ0, M.VZ1 = F["VX"]
    M.SLAB_S, M.SLAB_ALPHA, M.SLAB_LIFT, M.SLAB_TILT = F["SLAB"]
    M.DIL, M.CARVE = F["DIL_CARVE"]
    M.JOINT_W, M.JOINT_D = F["JOINT"]
    M.A_G, M.R_IN, M.R_OUT, M.P_G = A_G, R_IN, R_OUT, P_G
    M.FLANK_H, M.FLANK_D, M.FLANK_H2, M.FLANK_D2 = FLANK
    # The grass ribs follow the ridges (`slope_h` reads SPINES' bearings).
    M.SPINES = tuple((ang, length, 3.0, 2.0) for ang, length, _p, _s in RIDGES)
    M.FANS = tuple((ang, half, length) for ang, half, length, _w in GULLIES)
    M.CLEFT_DEPTH, M.CLEFT_SIGMA = CLEFT_DEPTH, CLEFT_SIGMA
    M.mass = mountain_mass
    M.rock_high = rock_high
    M.granite_shader = snow_shader
    M.classify = _hills.classify
    M.FAN_APEX = fan_apexes()
    M._VOLUME.clear()
    # Invariants: the rim at the meadow level all round (the ring at 0, the flank easing in with no
    # slope there: under 0.2 m within 1 m of the outline, as the massif's), the summit inside the
    # volume's reach.
    ring = np.array(M.RING)
    assert np.abs(M.rise(ring[:, 0], ring[:, 1])).max() < 1e-6, f"{PIECE}: the ground rises at the rim"
    g = np.linspace(-44.0, 44.0, 441)
    X, Y = np.meshgrid(g, g)
    d = M.outline_dist(X, Y)
    near = (d > 0.0) & (d < 1.0)
    assert M.rise(X[near], Y[near]).max() < 0.2, f"{PIECE}: relief within 1 m of the rim"
    top = float(mountain_mass(np.array([SX]), np.array([SY]))[0])
    assert top + M.DIL < M.VZ1 - 1.0, f"{PIECE}: summit {top:.1f} m past the volume's top {M.VZ1}"
    print(f"{PIECE}: mass summit {top:.2f} m; fan apexes "
          f"{[(round(math.degrees(a)), round(math.hypot(x - SX, y - SY), 1)) for a, x, y, _h, _l in M.FAN_APEX]}")


def build(out, generator):
    """`_massif.build` for the mountain into the stage dir `out`, then the snow cap's masks."""
    configure()
    M.build(pathlib.Path(out), generator)
    share = dress_masks(out)
    print(f"{PIECE}: masks snow cap on {share:.4f} of the masks texels")
