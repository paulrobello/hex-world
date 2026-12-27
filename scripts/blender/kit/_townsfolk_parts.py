"""Parts for the townspeople after `person_cap`: each is that approved figure's own hands, sleeves, trousers,
collar and shoes warped to another build, with a new head, hair, trunk and skirts (PRD P6;
docs/kit/town-contract.md "People"). `person_cap` guards its export, so importing it only builds its charts;
its generator and `_townsfolk.py` stay as approved. One process builds one person, so a person's colours
simply replace the ones in `cap.C`.

Heads are authored in person_cap's sculpt coordinates (eyes at z 1.6335, chin 1.511, crown 1.748) as a face
plus layers of hair, scarf or hat lining: one star-shaped surface, whose outermost layer gives each texel its
material. `Build` places head, arms, hands, legs and shoes from a person's own heights."""
import copy
import math

import numpy as np

import _animals as an
import _fauna as fa
import _townsfolk as tf
import person_cap as cap
from lib import scene

ss, gauss, deg = tf.smoothstep, tf.gauss, math.radians
C, cloth, folds, tone = cap.C, cap.cloth, cap.folds, cap.tone
sym = lambda h: sorted([-x for x in h if x] + list(h))  # noqa: E731
EYE, CHIN = 1.6335, 1.511


def colours(**kw):
    C.update({k: fa.hexc(v) for k, v in kw.items()})


# Heads.

FEMALE = {
    "skull": ((0, 0.004, 1.656), (0.0765, 0.104, 0.092)),
    "face": ((0, 0.039, 1.603), (0.0650, 0.0715, 0.080)),
    "jaw": ((0.0330, 0.010, 1.572), (0.0085, 0.080, 1.5310), 0.0160, 0.0145),
    "chin": ((0, 0.0955, 1.5285), (0.0175, 0.0180, 0.0160)),
    "cheek": ((0.0335, 0.0725, 1.6000), (0.0290, 0.0285, 0.0270)),
    "neck": ((0, -0.020, 1.43), (0, -0.010, 1.56), 0.0500, 0.0440),
    "brow": ((0.000, 0.1005, 1.6530), (0.044, 0.0870, 1.6535), 0.0100, 0.0090),
    "socket": ((0.0335, 0.1190, 1.6335), (0.0175, 0.0150, 0.0105)),
    "bridge": ((0, 0.0985, 1.641), (0, 0.1205, 1.6000), 0.0066, 0.0076),
    "tip": ((0, 0.1235, 1.5985), (0.0092, 0.0098, 0.0090)),
    "ala": ((0.0090, 0.1155, 1.5940), (0.0058, 0.0088, 0.0062)),
    "nostril": ((0.0052, 0.1205, 1.5860), (0.0030, 0.0046, 0.0028)),
    "eye": ((0.0325, 0.0905, 1.6335), 0.0130),
    "lids": (0.0145, 0.0060, 0.0040),
}


def mouth(w=0.030, z=1.5572, smile=0.0070, up=1.0, low=1.0, f=0.0):
    """Mouth entries of a feature table and the paint's copy: half width, line height, corner lift, lip
    fullness, and `f` forward."""
    e = 0.0995 + (0.030 - w) * 0.7 + f
    return {"lip_up": ((0, 0.1172 + f, z + 0.0038), (w * 0.97, e, z + smile + 0.0003), 0.0048 * up, 0.0022),
            "lip_low": ((0, 0.1146 + f, z - 0.0052), (w * 0.80, e + 0.0017, z + 0.0010), 0.0050 * low, 0.0026),
            "mouth": ((0, 0.1235 + f, z), (w * 1.10, e, z + smile), 0.0006, 0.0008),
            "lips": (w, z, smile, up, low)}


def face(base=None, **kw):
    f = copy.deepcopy(cap.FACE)
    f.update(mouth())
    f.update(base or {})
    f.update(kw)
    return f


def prism(P, poly, f0, k=0.008):
    """The volume in front of f0 whose front view is `poly` (x, z): a face opening."""
    return tf.smax(tf.sd_poly(P[:, 0], P[:, 2], poly), f0 - P[:, 1], k)


def mirror(poly):
    """A closed outline from its left half, listed top to bottom from x = 0 to x = 0."""
    return poly + [(-x, z) for x, z in poly[::-1] if x > 1e-9]


def strands(P, along=(0.0, -0.60, 0.80), fine=0.0075, long=0.050, seed=9):
    """Locks of hair, about [-0.5, 0.5]: noise drawn out along a direction in the (x, f, z) frame, or, for
    along = ("fall", x, f), running down from a crown at (x, f)."""
    if along[0] == "fall":
        q = P[:, :2] - np.array(along[1:])
        r = np.linalg.norm(q, axis=1)
        u = q / np.maximum(r, 1e-6)[:, None] * 0.085 / fine
        s = (P[:, 2] - 1.70 - 0.6 * np.minimum(r, 0.09)) / long
        v = lambda k, sd: an.vnoise(np.column_stack([u * k, s]), 1.0, sd)  # noqa: E731
        return (0.6 * v(1.0, seed) + 0.4 * v(2.1, seed + 1) - 0.5) * ss(0.006, 0.035, r)
    d = np.array(along, float) / np.linalg.norm(along)
    s = P @ d
    Q = P - s[:, None] * d
    Q = np.column_stack([Q / fine, s / long])
    v = lambda k, sd: an.vnoise(np.stack([Q[:, 0] + 0.5 * Q[:, 1], Q[:, 2] + 0.5 * Q[:, 1], Q[:, 3]], 1) * k, 1.0, sd)  # noqa: E731
    return 0.6 * v(1.0, seed) + 0.4 * v(2.1, seed + 1) - 0.5


class Layer:
    """sdf(P) in sculpt coordinates; relief(P) along the ray; paint(P, cav) -> (rgb, rough)."""

    def __init__(self, sdf, relief, paint):
        self.sdf, self.relief, self.paint = sdf, relief, paint


def hair_layer(sdf, col="hair", dark="hair_dark", along=(0.0, -0.60, 0.80), wave=None, depth=0.0024, light=None):
    st = lambda P: strands(P, along)  # noqa: E731

    def relief(P):
        return depth * st(P) + (wave(P) if wave else 0.0)

    def paint(P, cav):
        k = 0.58 + 0.75 * st(P) + 0.30 * tone(P, 0.03, 8) - np.clip(cav * 130, -0.3, 0.6)
        rgb = fa.mix(np.tile(C[dark], (len(P), 1)), C[col], np.clip(k, 0, 1))
        if light:
            rgb = fa.mix(rgb, C[light], 0.55 * ss(0.62, 1.05, k))
        return rgb, 0.60
    return Layer(sdf, relief, paint)


class PersonHead(tf.Head):
    """tf.Head whose sculpt is scaled and then moved: world = P * scale + off."""

    def __init__(self, *a, off=(0, 0, 0), **kw):
        super().__init__(*a, **kw)
        self.off = np.array(off, float)

    def place(self, P):
        return P * self.scale + self.off

    def features(self, P):
        return (P - self.off) / self.scale


# Bodies.

class Build:
    """One person's frame. rig: hip, knee, ankle, shoulder, elbow, wrist heights (m). sx, st: shoulder width
    and thickness against person_cap's; kz: armhole height; ka: arm thickness; hand, foot: sizes."""

    def __init__(self, piece, out, height, hip, knee, ankle, shoulder, elbow, wrist, sx, st, kz, ka, hand, foot,
                 foot_x=None, neck=1.0, shoulder_f=-0.012):
        self.piece, self.out, self.height = piece, out, height
        self.hip, self.knee, self.ankle, self.shoulder, self.elbow, self.wrist = hip, knee, ankle, shoulder, elbow, wrist
        self.sx, self.st, self.kz, self.ka, self.hand, self.foot, self.neck = sx, st, kz, ka, hand, foot, neck
        self.foot_x = foot_x if foot_x is not None else 0.096 * sx
        self.charts, self.lips = [], []
        self.rig = {**{k: v for k, v in cap.RIG.items() if k in ("partCodes", "frame", "tc1")},
                    "hipY": hip, "kneeY": knee, "ankleY": ankle, "shoulderY": shoulder, "shoulderZ": shoulder_f,
                    "elbowY": elbow, "height": height}
        scene.reset_scene(piece)

    def finish(self, generator):
        plain = tf.paint_maps

        def finite(*args):
            # A person with one garment has no texels to average for the other, and NaN is not JSON.
            return {k: v for k, v in plain(*args).items() if not (isinstance(v, float) and math.isnan(v))}
        tf.paint_maps = finite
        try:
            return tf.finish_person(self.piece, self.charts, self.lips, self.rig, self.out, generator)
        finally:
            tf.paint_maps = plain

    def warped(self, ch, fn, name=None, paint=None, **kw):
        """person_cap's chart `ch` seen through fn(P). Its motion and paint still see its own points."""
        memo = {}

        def own(a, t):
            k = (len(a), float(a[0]), float(a[-1]), float(t[0]), float(t[-1]), float(np.sum(a)), float(np.sum(t)))
            if k not in memo:
                memo.clear()
                memo[k] = ch.surf(a, t)
            return memo[k]
        p = paint or ch.paint
        arg = dict(weight=ch.weight, mirror=ch.mirror, skip=ch.skip, eps=ch.eps, share=ch.share, group=ch.group,
                   density_a=ch.density_a, loop=ch.loop, facing=ch.facing, outward=ch.outward)
        cols, rows = kw.pop("cols", ch.cols), kw.pop("rows", ch.rows)
        t = kw.pop("t", (ch.t0, ch.t1))
        arg.update(kw)
        c = tf.Chart(name or ch.name, lambda a, t: fn(ch.surf(a, t)), (ch.a0, ch.a1), t, cols, rows,
                     lambda a, t, P: ch.motion(np.asarray(a, float), np.asarray(t, float), own(np.asarray(a, float), np.asarray(t, float))),
                     lambda a, t, P, cav: p(a, t, own(a, t), cav), **arg)
        self.charts.append(c)
        return c

    # Heights: person_cap's arm (shoulder 1.385, elbow 1.10, wrist 0.872) onto this person's.
    def arm_z(self, z):
        z = np.asarray(z, float)
        lo = self.elbow + (z - 1.10) * (self.elbow - self.wrist) / 0.228
        sh = self.shoulder + (z - 1.385) * self.kz
        top = self.elbow + (z - 1.10) * (self.shoulder - 0.100 * self.kz - self.elbow) / 0.185
        return np.where(z < 1.10, lo, np.where(z < 1.285, top, sh))

    def arm(self, P):
        x = 0.193 * self.sx + (P[:, 0] - 0.193) * self.ka
        return np.stack([x, -0.012 + (P[:, 1] + 0.012) * self.ka, self.arm_z(P[:, 2])], 1)

    def zb(self, z):
        """person_cap's shoulder and neck heights here."""
        return self.shoulder + (np.asarray(z, float) - 1.385) * self.kz

    def head(self, f, layers, eye_z, scale, paint, el_top=90, cols=None, relief=None, weight=1.0, lod_cols=None, web=0.0, top0=(57, 43)):
        """The head chart. f: feature table; layers: Layers over the face; paint: options of `face_paint`.
        web: metres the outer layer's paint reaches over the skin below the ears, where the surface bridges from
        hanging hair to the neck. top0: LOD0's rows between the crown and the brow, in degrees."""
        scale = np.array(scale, float)
        off = np.array([0, -0.017 * (1 - scale[1]) * 0, eye_z - EYE * scale[2]])
        (nx, nf, _), *rest = f["neck"]
        f = {**f, "neck": ((nx, nf, 1.34), *rest)}  # long enough to stand in any collar
        base = tf.face_sdf(f)
        allv = [base] + [y.sdf for y in layers]

        def sdf(P):
            d = allv[0](P)
            for g in allv[1:]:
                d = np.minimum(d, g(P))
            return d

        def masks(P, w=0.0011, reach=0.0):
            d, out = allv[0](P) + reach * ss(1.602, 1.588, P[:, 2]), []
            for g in allv[1:]:
                e = g(P)
                out.append(ss(-w, w, d - e))
                d = np.minimum(d, e)
            return out

        def rel(P):
            r = np.zeros(len(P)) if relief is None else relief(P)
            for m, y in zip(masks(P, 0.0025), layers):
                r = r * (1 - m) + m * y.relief(P)
            return r
        neck_z = (self.zb(1.432) - off[2]) / scale[2]
        # The neck's own radius at its foot, so the last ring lies at neck_z all round.
        ha = np.linspace(-math.pi, math.pi, 73)
        hr = tf.march(base, np.array([0, 0.012, neck_z]), np.stack([np.sin(ha), np.cos(ha), 0 * ha], 1), 0.004, 0.12)
        h = PersonHead(sdf, (0, 0.012, 1.612), deg(el_top), neck_z, lambda a: np.interp(a, ha, hr), relief=rel,
                       scale=scale, off=off)
        self.head_shape = h
        pf = face_paint(f, **paint)

        def pt(a, t, P, cav):
            Q = h.features(P)
            res = pf(Q, cav)
            rgb, rough = res["rgb"], res["rough"]
            for m, y in zip(masks(Q, reach=web), layers):
                c, r = y.paint(Q, cav)
                rgb = fa.mix(rgb, c, m)
                rgb = rgb * (1 - 0.45 * 4 * m * (1 - m))[:, None]
                rough = rough + (r - rough) * m
                res["ao"] = res["ao"] + (1 - res["ao"]) * m * 0.7
            return {**res, "rgb": np.clip(rgb, 0, 1).astype(np.float32), "rough": rough}

        crown = [] if el_top < 60 else [73]
        z0, z1 = self.zb(1.455), self.zb(1.510)

        def rows(front, side, back, crown=tuple(crown)):
            def r(a):
                d = abs(math.degrees(a))
                els = front if d < 40 else side if d < 112 else back
                return [0.0] + [x for x in (h.t_of(a, deg(e)) for e in [*crown, *els]) if 0.02 < x < 0.985] + [1.0]
            return r
        top, top0 = ([46], list(top0)) if crown else ([], [])
        half = cols or ([5.5, 11.5, 21, 31, 42, 54, 68, 84, 101, 120, 140, 160] if crown else [5.5, 11.5, 21, 31, 42, 57, 76, 98, 125, 152])
        lc = lod_cols or ([7, 15, 27, 48, 78, 110, 145], [25, 65, 110])
        self.charts.append(tf.Chart(
            "head", h.surf, (-math.pi, math.pi), (0, 1),
            {0: [deg(x) for x in [-180] + sym([0] + half) + [180]], 1: [deg(x) for x in [-180] + sym([0] + lc[0]) + [180]],
             2: [deg(x) for x in [-180] + sym([0] + lc[1]) + [180]]},
            {0: rows(top0 + [30] * bool(crown) + cap.FRONT_EL[1:-1], top0 + [29, 17, 7.5, -6, -18, -29, -40, -52], top0 + [27, 10, -8, -24, -40]),
             1: rows(top + cap.FRONT_EL1[1:-1], top + [16, -8, -28, -46], top + [5, -24]),
             2: rows([24, 2, -14, -36], [18, -10, -36], [10, -26], [54] if crown else [])},
            lambda a, t, P: (np.full(len(P), tf.HEAD), ss(z0, z1, P[:, 2])), pt, weight=weight, group="head",
            eps=(deg(2.2), 0.012), density_a=lambda a: 0.42 + 0.58 * ss(deg(80), deg(48), np.abs(a))))
        return h

    def ears(self, dx=0.0):
        """person_cap's ears on this head; dx moves them out (sculpt metres)."""
        ch = next(c for c in cap.charts if c.name == "ear")
        self.warped(ch, lambda P: self.head_shape.place(cap.head.features(P) + np.array([dx, 0, 0])))

    def torso(self, low, relief, paint, rows, t0=0.0, motion=None, back_neck=1.0, weight=0.60, cols=None, neck_top=None):
        """The trunk, closed all round (a = 0 the front, + the left). low: stations (key < 0.64, half width,
        front, back, centre f, exponent, z side, front, back); the shoulders are person_cap's, warped."""
        up = []
        for k, w, fr, bk, cf, e, zs, zf, zk in cap_stations():
            n = float(ss(0.80, 0.95, k))
            sx, st = self.sx * (1 - n) + self.neck * n, self.st * (1 - n) + self.neck * n
            zk = zk - (1 - back_neck) * 0.045 * n
            up.append((k, w * sx, fr * st, bk * st, cf, e, *(float(self.zb(z)) for z in (zs, zf, zk))))
        self.coat = coat = tf.Coat(sorted(list(low) + up))

        def surf(a, t):
            a, t = np.asarray(a, float), np.asarray(t, float)
            m, t = cap.round_hole(np.abs(a), t)
            phi = np.where(a < 0, -m, m)
            P = coat.at(phi, t)
            v = tf.pchip(coat.k, coat.v, t)
            r = (P - np.stack([0 * t, v[:, 3], v[:, 5]], 1)) * np.array([1, 1, 0])
            r /= np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-9)
            u = ss(0.78, 0.92, t)[:, None]
            n = r * (1 - 0.55 * u) + np.array([0, 0, 1]) * u
            n /= np.linalg.norm(n, axis=1, keepdims=True)
            return P + n * relief(P, phi, t)[:, None]
        self.torso_surf = surf
        co = cols or ([0, 20, 38, 58, 91, 124, 152, 180], [0, 30, 58, 91, 124, 180], [0, 58, 91, 124, 180])
        c = tf.Chart("coat", surf, (-math.pi, math.pi), (t0, 1), {i: [deg(x) for x in sym(co[i])] for i in range(3)}, rows,
                     motion or tf.const_motion(tf.BODY, 0), paint, weight=weight, skip=lambda a, t: cap.in_hole(abs(a), t),
                     eps=(deg(4), 0.012), density_a=lambda a: 0.72 + 0.28 * ss(deg(75), deg(45), np.abs(a)))
        self.charts.append(c)
        self.lips.append(tf.Lip(c, "t", 1.0, lambda P, N: np.array([1, 1, 0]) * (np.array([0, -0.016, 0]) - P) * 0.26
                                - np.array([0, 0, 0.016]), -0.012, lods=(0, 1)))
        return c

    def armhole(self, acc, lod, mir):
        s = -1 if mir else 1
        lo, hi = self.zb(1.24), self.zb(1.475)
        return tf.boundary_loop(acc, "torso", lambda p: s * p[0] > 0.150 * self.sx and lo < p[2] < hi)

    def sleeves(self, paint=None, short=None, relief=None):
        """person_cap's sleeves. short: person_cap height at which a rolled sleeve ends."""
        ch = next(c for c in cap.charts if c.name == "sleeve")
        if short is None:
            # A row just above the cuff's turn: at 0.965 the normal already points down and shades the forearm.
            rows = {i: sorted({*r, 0.94} if i == 0 else {0.94 if t == 0.965 else t for t in r}) for i, r in ch.rows.items()}
            return self.warped(ch, self.arm, paint=paint, loop=self.armhole, rows=rows)
        te = cap.T_ELB
        t1 = te(short)

        def fn(a, t):
            P = ch.surf(a, t)
            d = 0.0045 * ss(t1 - 0.135, t1 - 0.125, t) - 0.0024 * gauss(t, t1 - 0.066, 0.004)
            r = P - np.stack([np.interp(t, cap.sleeve.k, cap.sleeve.v[:, i]) for i in range(3)], 1)
            r[:, 2] = 0
            r /= np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-9)
            return self.arm(P + r * d[:, None])
        rows = {0: [0.05, 0.095, 0.145, 0.23, te(1.145), te(1.10), t1 - 0.012, t1], 1: [0.05, 0.10, 0.17, te(1.145), te(1.10), t1],
                2: [0.10, te(1.12), t1]}
        c = tf.Chart("sleeve", fn, (0, tf.TAU), (0, t1), ch.cols, rows, ch.motion, paint or ch.paint, weight=0.55, mirror=True,
                     group="arm", loop=self.armhole, eps=(deg(8), 0.014))
        self.charts.append(c)
        self.lips.append(tf.Lip(c, "t", t1, lambda P, N: -0.016 * N, -0.02, lods=(0, 1, 2)))
        return c

    def forearms(self, top, r=1.0):
        """Bare forearms from inside a rolled sleeve (person_cap height `top`) to the wrist."""
        kn = [(0.0, 0.2765, -0.012, top, 0.0400 * r, 0.0400 * r, 2.0), (0.22, 0.2790, -0.012, 1.065, 0.0415 * r, 0.0420 * r, 2.0),
              (0.45, 0.2845, -0.010, 1.000, 0.0400 * r, 0.0395 * r, 2.0), (0.75, 0.2885, -0.004, 0.925, 0.0320 * r, 0.0290 * r, 2.05),
              (1.0, 0.2900, 0.0, 0.868, 0.0262, 0.0212, 2.15)]
        tube = tf.Tube(kn, lambda t: (np.tile([0.0, 1, 0], (len(t), 1)), np.tile([1.0, 0, 0], (len(t), 1))))

        def paint(a, t, P, cav):
            return {"rgb": cap.skin_hand(P, cav, 0.10), "rough": 0.56, "snow": 0.0, "wet": 0.25, "ao": 1 - 0.45 * ss(0.30, 0.05, t)}
        self.charts.append(tf.Chart("forearm", lambda a, t: self.arm(tube.surf(a, t)), (0, tf.TAU), (0, 1),
                                    {0: tf.ring_cols(8), 1: tf.ring_cols(6), 2: tf.ring_cols(4)},
                                    {0: [0, 0.30, 0.65, 1], 1: [0, 0.35, 1], 2: [0, 1]}, tf.const_motion(tf.ARM_L), paint,
                                    weight=0.70, mirror=True, group="arm", eps=(deg(8), 0.02)))

    def hands(self, cuff=None):
        """person_cap's hands at this wrist. cuff: a colour showing under the sleeve, None for bare skin."""
        w = self.arm(cap.WR[None])[0]

        def paint(a, t, P, cav):
            old = C["shirt"]
            s = (P - cap.WR) @ cap.HD / cap.HS
            C["shirt"] = C[cuff] if cuff else C["skin"]
            r = cap.paint_palm(a, t, P, cav)
            C["shirt"] = old
            if cuff is None:
                r["rgb"] = np.where((s < 0.013)[:, None], cap.skin_hand(P, cav), r["rgb"])
                r["ao"] = np.maximum(r["ao"], ss(0.024, 0.018, s))
            return r
        for n in ("palm", "finger2", "finger1", "finger3", "finger4", "thumb"):
            ch = next(c for c in cap.charts if c.name == n)
            self.warped(ch, lambda P: w + (P - cap.WR) * self.hand, paint=paint if n == "palm" else None)

    def foot_place(self, P):
        return np.stack([self.foot_x + (P[:, 0] - 0.096) * self.foot, P[:, 1] * self.foot, P[:, 2] * self.foot], 1)

    def shoes(self, pump=False):
        ch = next(c for c in cap.charts if c.name == "shoe")
        if not pump:
            return self.warped(ch, self.foot_place)

        def low(P):
            """A court shoe: a lower upper and a slim heel, the foot showing in the opening."""
            f, z = P[:, 1], P[:, 2]
            x = P[:, 0] - 0.096
            k = np.interp(f, [-0.09, -0.05, 0.0, 0.05, 0.10, 0.195], [0.80, 0.72, 0.70, 0.74, 0.86, 0.95])
            arch = 0.016 * ss(-0.040, -0.026, f) * ss(0.080, 0.030, f) * ss(0.020, 0.0, z)
            w = 0.90 - 0.16 * ss(0.135, 0.195, f) - 0.10 * ss(-0.02, -0.06, f) * ss(0.03, 0.0, z)
            return np.stack([0.096 + x * w, f, z * k + arch], 1)

        def paint(a, t, P, cav):
            z, f, x = P[:, 2], P[:, 1], np.abs(P[:, 0] - 0.096 - P[:, 1] * math.tan(cap.TOE_OUT))
            r = ch.paint(a, t, P, cav)
            leather = cloth(P, cav * 0.3, 111, "shoe", "shoe_dark", 0.16)
            sole = ss(0.0135, 0.0120, z)
            leather = fa.mix(leather, C["sole"], sole)
            op = tf.sd_poly(f, x, [(-0.074, -0.01), (0.076, -0.01), (0.070, 0.017), (0.045, 0.027), (-0.03, 0.026), (-0.062, 0.020)])
            m = ss(0.0010, -0.0010, op) * ss(0.045, 0.055, z)
            rgb = fa.mix(leather, C["shoe_dark"], 0.7 * gauss(op, 0.0014, 0.0014) * ss(0.045, 0.055, z))
            r["rgb"] = fa.mix(rgb, np.tile(C["leg"], (len(P), 1)), m)
            return r
        return self.warped(ch, lambda P: self.foot_place(low(P)), paint=paint)

    def low_legs(self, knots, top, bare=True, hem_lift=False):
        """Legs seen only below a hem: tubes from `top` (hidden in the skirt) down. knots: z, centre f,
        half width, front, back radii as (z, cf, rx, rf)."""
        k = np.array(sorted(knots, key=lambda r: -r[0]), float)
        z1 = k[-1, 0]
        zt = lambda t: top + (z1 - top) * t  # noqa: E731

        def surf(a, t):
            z = zt(np.asarray(t, float))
            v = tf.pchip(-k[:, 0], k[:, 1:], -z)
            c, s = np.cos(a), np.sin(a)
            x = self.foot_x + np.interp(z, [self.ankle, self.knee], [0.0, -0.006]) + v[:, 1] * tf.sexp(s, 2.05)
            P = np.stack([x, v[:, 0] + v[:, 2] * tf.sexp(c, 2.05), z], 1)
            if not bare:
                r = np.stack([s, c, 0 * s], 1)
                d = 0.013 * folds(P, 0.045, 0.10, 411, -0.4) * gauss(z, z1 + 0.06, 0.06) + 0.0022 * gauss(np.abs(np.angle(np.exp(1j * a))), 0.0, 0.09)
                P = P + r * d[:, None]
                P[:, 2] += ss(z1 + 0.05, z1, z) * (0.006 * np.maximum(c, 0) - 0.014 * np.maximum(-c, 0))
            return P

        def paint(a, t, P, cav):
            if bare:
                rgb = np.tile(C["leg"], (len(P), 1)) * (1 + 0.05 * tone(P, 0.03, 15))[:, None]
                rgb = fa.mix(rgb.astype(np.float32), C["skin_red"], 0.18 * gauss(P[:, 2], self.ankle + 0.02, 0.03))
                return {"rgb": rgb, "rough": 0.55, "snow": 0.0, "wet": 0.25, "ao": 1 - 0.30 * ss(self.knee - 0.20, self.knee, P[:, 2])}
            return {"rgb": cloth(P, cav, 101), "rough": 0.80, "lower": 1.0, "snow": 0.05, "wet": 0.4,
                    "ao": 1 - 0.35 * ss(self.knee - 0.20, self.knee, P[:, 2])}
        K, A = self.knee, self.ankle
        T = lambda *zs: sorted((z - top) / (z1 - top) for z in zs)  # noqa: E731
        mid = (K - 0.05 + A + 0.06) / 2
        end = [z1] if not bare else [A, z1]
        r0 = [top, K + 0.045, K, K - 0.045, mid, A + 0.055] + end
        c = tf.Chart("leg", surf, (0, tf.TAU), (0, 1), {0: tf.ring_cols(8), 1: tf.ring_cols(6), 2: tf.ring_cols(4)},
                     {0: T(*r0), 1: T(top, K, K - 0.05, mid, A + 0.05, z1), 2: T(top, K - 0.03, z1)},
                     tf.const_motion(tf.LEG_L), paint, weight=0.50, mirror=True, group="leg", eps=(deg(8), 0.02))
        self.charts.append(c)
        if not bare:
            self.lips.append(tf.Lip(c, "t", 1.0, lambda P, N: -0.03 * N, -0.02, lods=(0, 1, 2)))
        return c

    def trousers(self, wide, deep, waist, paint=None, relief=None, thigh=1.0, cuff=1.0, cut=None):
        """person_cap's trousers to a visible waistband at height `waist`. wide, deep: pelvis scales; thigh, cuff:
        leg girth at the crotch and the hem. cut(a, z): person_cap heights and columns left out."""
        ch = next(c for c in cap.charts if c.name == "leg")
        crotch = self.hip - 0.158 * self.hip / 0.90
        zk = [0.0, cap.TROUSER_HEM, 0.49, cap.CROTCH, 1.0]
        zv = [0.0, self.ankle - 0.005, self.knee, crotch, waist]

        def fn(P):
            x, f, z = P.T
            u = ss(cap.CROTCH - 0.10, cap.CROTCH, z)
            g = np.interp(z, [0.08, 0.49, cap.CROTCH], [cuff, (cuff + thigh) / 2, thigh])
            low = self.foot_x + (x - 0.097) * g
            xx = np.maximum(low, 0.003 * (x > 0)) * (1 - u) + x * wide * u
            q = np.stack([np.where(x <= 1e-9, 0.0, xx), f * (g * (1 - u) + deep * u), np.interp(z, zk, zv)], 1)
            return q + (relief(q) if relief else 0.0)
        c = self.warped(ch, fn, paint=paint, rows={**ch.rows, 2: [0.0, *sorted(ch.rows[2])[1:]]}, skip=lambda a, t: (lambda z: (a > cap.AW and z > cap.CROTCH) or bool(cut and cut(a, z)))(1.0 + (cap.TROUSER_HEM - 1.0) * t))
        self.lips.append(tf.Lip(c, "t", 1.0, lambda P, N: -0.035 * N, -0.012, lods=(0, 1, 2)))
        return c

    def inside(self, ch, cols, rows, inset=0.006):
        """The inner face of a skirt, coat or apron, on the garment's own texels, in every LOD."""
        def surf(a, t):
            P = ch.surf(a, t)
            return P - ch.normal(a, t) * inset
        c = tf.Chart(ch.name + "_in", surf, (ch.a0, ch.a1), (ch.t0, ch.t1), cols, rows, ch.motion, ch.paint, weight=ch.weight,
                     share=ch.name, outward=-ch.outward, group="lining", eps=ch.eps, facing=ch.facing, weld=True, density_a=ch.density_a)
        self.charts.append(c)
        return c

    def collar(self, col, r=1.0, z=0.0, upper=False, long=1.0, dark=None):
        """person_cap's shirt collar at this neck. upper: it belongs to the upper garment."""
        ch = next(c for c in cap.charts if c.name == "collar")
        zn = float(self.zb(1.47))

        def fn(P):
            q = P - np.array([0, -0.017, 1.47])
            s = self.neck * r
            return np.array([0, -0.017, zn + z]) + q * np.array([s, s, self.kz]) * np.where(q[:, 2:] < 0, np.array([[1, 1, long]]), 1.0)

        def paint(a, t, P, cav):
            rgb = cloth(P, cav, 95, None if upper else col, None if upper else (dark or "shirt_dark"), 0.06)
            st = gauss(t, 0.93, 0.012) + gauss(a, 0.035, 0.006) * (t > 0.3)
            return {"rgb": (rgb * (1 - 0.16 * st - 0.20 * ss(0.2, 0.0, t))[:, None]).astype(np.float32), "rough": 0.78, "snow": 0.05, "wet": 0.35,
                    "upper": 1.0 if upper else 0.0}
        c = self.warped(ch, fn, paint=paint)
        self.lips.append(tf.Lip(c, "a", 0.0, lambda P, N: -0.007 * N, 0.03, rng=(0.25, 1), lods=(0,)))
        return c


def cap_stations():
    k, v = cap.coat.k, cap.coat.v
    return [(float(a), *map(float, b)) for a, b in zip(k, v) if a >= 0.64]


def hem_motion(z0, z1):
    """Part 6 from U = 0 at height z0 to 1 at z1 and below. It rises early so a thigh cannot outrun it."""
    def m(a, t, P):
        u = ss(z0, z1, P[:, 2])
        u = np.where(u < 1e-4, 0.0, u)
        return np.where(u > 0, tf.HEM, tf.BODY), u
    return m


def compose(P, cav, parts, seed=71, amp=0.17):
    """Cloth painted in regions, later over earlier. parts: (sd, base colour | "upper" | "lower", dark), sd the
    distance in metres inside the region's edge (None: everywhere). Contact shade lies on each edge, which
    also hides the masks' coarser texels there."""
    n = len(P)
    rgb, up, lo = None, np.zeros(n), np.zeros(n)
    for i, (m, base, dark) in enumerate(parts):
        g = base in ("upper", "lower")
        c = cloth(P, cav, seed + 7 * i, None if g else base, None if g else dark, amp if g else min(amp, 0.10))
        sd = np.broadcast_to(np.asarray(1.0 if m is None else m, float), n)
        m = ss(-0.0021, 0.0021, sd)
        if rgb is None:
            rgb = c
        else:
            rgb = fa.mix(rgb, c, m) * (1 - 0.45 * gauss(sd, 0.0, 0.0034))[:, None].astype(np.float32)
        up = up * (1 - m) + m * (base == "upper")
        lo = lo * (1 - m) + m * (base == "lower")
    return {"rgb": np.clip(rgb, 0, 1).astype(np.float32), "upper": up, "lower": lo}


def buttons(P, pts, r=0.0095, h=0.0048):
    """Relief of round buttons at (x, z) on the front."""
    d = np.zeros(len(P))
    for bx, bz in pts:
        q = np.hypot(P[:, 0] - bx, P[:, 2] - bz)
        d += (P[:, 1] > 0) * (h * ss(r, r * 0.80, q) - 0.3 * h * ss(r * 0.55, r * 0.38, q) - 0.25 * h * gauss(q, r * 1.2, r * 0.17))
    return d


def face_paint(f, cheek=0.62, lip="lip", lip_k=0.75, brow=(0.0150, 0.0500, 1.6497, 0.0052, 0.0046), brow_k=0.90, iris=0.0056, lash=0.92,
               age=0.0, shade_top=0.38, stubble=0.0, lid=None):
    """Skin, lips, eyes and brows on the feature table `f` (sculpt coordinates). brow: inner and outer x,
    height, arch, half thickness. age 0..1: folds beside the nose and mouth, under the eyes, on the brow."""
    w, z0, smile, up_k, low_k = f["lips"]
    (nx, nf, nz), nr = f["nostril"]
    tip = f["tip"][0]
    ec, (lw, *_) = f["eye"][0], f["lids"]

    def paint(P, cav):
        n = len(P)
        X, y, z = np.abs(P[:, 0]), P[:, 1], P[:, 2]
        front = y > 0.06
        rgb = np.tile(C["skin"], (n, 1))
        rgb = fa.mix(rgb, C["skin_red"], np.clip(
            cheek * gauss(X, 0.044, 0.021) * gauss(z, 1.594, 0.021) * (y > 0.03)
            + 0.45 * gauss(X, 0, 0.015) * gauss(z, tip[2] - 0.004, 0.011) * (y > tip[1] - 0.010)
            + 0.22 * gauss(X, 0, 0.022) * gauss(z, 1.520, 0.014) * (y > 0.05) + 0.18 * (0.5 + tone(P, 0.05, 21)), 0, 1))
        keep = 1 - gauss(X, 0, 0.022) * gauss(z, z0 - 0.014, 0.010)
        rgb = fa.mix(rgb, C["skin_dark"], np.clip(cav * 80, 0, 0.30) * keep + 0.40 * ss(1.512, 1.488, z) * (y > -0.02)
                     + 0.12 * ss(0.045, 0.075, X) * ss(1.60, 1.55, z) * front)
        rgb *= (1 + 0.05 * tone(P * np.array([1, 1, 0.4]), 0.012, 31))[:, None]
        if stubble:
            b = ss(1.590, 1.565, z) * ss(1.500, 1.520, z) * (y > 0.0) * (1 - gauss(np.hypot(X, z - z0), 0, 0.018))
            rgb = fa.mix(rgb, C["hair_dark"], stubble * b * (0.7 + 0.6 * tone(P, 0.004, 77)))
        if age:
            fold = lambda pts, s: gauss(tf.sd_line(X, z, pts), 0, s) * front  # noqa: E731
            lines = (0.9 * fold([(nx + 0.009, nz + 0.010), (w * 0.92, z0 + 0.014), (w * 1.20, z0 - 0.002)], 0.0016)
                     + 0.6 * fold([(ec[0] - 0.013, ec[2] - 0.0085), (ec[0], ec[2] - 0.0125), (ec[0] + 0.012, ec[2] - 0.0095)], 0.0013)
                     + 0.5 * fold([(ec[0] + 0.018, ec[2] + 0.002), (ec[0] + 0.026, ec[2] + 0.006)], 0.0009)
                     + 0.5 * fold([(ec[0] + 0.018, ec[2] - 0.002), (ec[0] + 0.026, ec[2] - 0.005)], 0.0009)
                     + 0.4 * fold([(0.0, 1.6745), (0.030, 1.6765)], 0.0011))
            rgb = fa.mix(rgb, C["skin_dark"], np.clip(age * 0.62 * lines, 0, 0.8))
        rough = np.full(n, 0.55, np.float32)
        q = np.clip(X / w, 0, 1)
        top = z0 + 0.0068 * up_k + (smile * 1.2 - 0.0068 * up_k) * q ** 1.7 - 0.0010 * gauss(X, 0, 0.004)
        bot = z0 - 0.0082 * low_k + (smile * 0.92 + 0.0082 * low_k) * q ** 1.9
        lips = ss(-0.0007, 0.0007, top - z) * ss(-0.0009, 0.0009, z - bot) * ss(1.02, 0.95, X / w) * front
        rgb = fa.mix(rgb, C[lip], lip_k * lips)
        line = gauss(z, z0 + smile * (X / (w * 1.10)) ** 1.8, 0.0011) * ss(w * 1.17, w * 1.06, X) * front
        rgb = fa.mix(rgb, C["skin_dark"] * 0.55, 0.80 * line)
        rough -= 0.12 * lips
        nos = np.sqrt(((X - nx) / (nr[0] * 1.05)) ** 2 + ((y - nf + 0.001) / (nr[1] * 1.35)) ** 2 + ((z - nz - 0.0025) / (nr[2] * 1.0)) ** 2)
        rgb = fa.mix(rgb, np.array([0.30, 0.15, 0.12], np.float32), 0.80 * ss(1.15, 0.8, nos))
        up, low = tf.lid_lines(f, X)
        inw = ss(1.0, 0.96, np.abs(X - ec[0]) / lw) * front
        eye = ss(-0.0004, 0.0004, np.minimum(up - z, z - low)) * inw
        ew = fa.mix(np.tile(C["white"], (n, 1)), C["skin_dark"], 0.35 * ss(0.0030, 0.0, up - z) + 0.25 * ss(0.7, 1.0, np.abs(X - ec[0]) / lw))
        d = np.hypot((X - ec[0] + 0.0004) * 1.06, z - ec[2] - 0.0007)
        ew = fa.mix(ew, C["iris"], ss(iris, iris - 0.0006, d))
        ew = fa.mix(ew, C["pupil"], np.maximum(ss(0.0027, 0.0021, d), 0.8 * gauss(d, iris - 0.0002, 0.0005)))
        gl = np.hypot(X - ec[0] - np.sign(P[:, 0]) * 0.0016, z - ec[2] - 0.0024)
        ew = fa.mix(ew, np.array([1, 1, 1], np.float32), 0.9 * ss(0.0012, 0.0007, gl))
        rgb = fa.mix(rgb, ew, eye)
        rough = np.where(eye > 0.5, 0.22, rough)
        if lid:
            rgb = fa.mix(rgb, C[lid], 0.30 * gauss(z, up + 0.0030, 0.0026) * inw * (z > up))
        rgb = fa.mix(rgb, C["lash"], lash * gauss(z, up + 0.0005, 0.0010) * inw)
        rgb = fa.mix(rgb, C["skin_dark"] * 0.8, 0.45 * gauss(z, low - 0.0004, 0.0008) * inw
                     + 0.45 * gauss(z, up + 0.0040, 0.0011) * ss(1.1, 0.8, np.abs(X - ec[0]) / lw) * front)
        b0, b1, bz, arch, th = brow
        s = np.clip((X - b0) / (b1 - b0), 0, 1)
        mid = bz + arch * np.sin(np.pi * np.clip(s * 0.85 + 0.12, 0, 1)) - 0.0020 * s
        half = th * (1 - 0.60 * s) + 0.0005 * tone(P, 0.004, 41)
        br = ss(0.0010, -0.0006, np.abs(z - mid) - half) * ss(b0 - 0.001, b0 + 0.001, X) * ss(b1, b1 - 0.0015, X) * front
        rgb = fa.mix(rgb, C["brow"], brow_k * br)
        shade = 1 - shade_top * ss(1.640, 1.672, z) - 0.30 * ss(1.50, 1.47, z) - 0.35 * ss(1.15, 0.8, nos)
        return {"rgb": np.clip(rgb, 0, 1).astype(np.float32), "rough": rough, "snow": 0.05, "wet": 0.25, "ao": shade}
    return paint
