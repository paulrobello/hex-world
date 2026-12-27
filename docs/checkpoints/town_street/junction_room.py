"""How much room a three-way town junction leaves (docs/kit/town-contract.md "Street" and "Buildings"), measured
by sampling rectangles, not built: python3 docs/checkpoints/town_street/junction_room.py

One corner between the arms at 0 and 120 degrees. `_road_bend.py`: the kerb face turns the corner with radius
RHO_F about (MOUTH, 3 + RHO_F)."""
import math

A = 16 * math.cos(math.radians(30))
MOUTH = 4.0
RHO_F = (MOUTH - 3 / math.tan(math.radians(60))) * math.tan(math.radians(60))
KERB_BACK, SIDE, FRONT, DEPTH, PROUD = 3.25, 5.30, 5.70, 5.80, 0.35


def arm_distance(p):
    """Distance to the nearer arm's centre line, for a point between the arms."""
    return min(p[1], p[0] * math.sin(math.radians(120)) - p[1] * math.cos(math.radians(120)))


def on_pavement(p):
    """Whether p is on the rounded corner of the pavement, outside the straight arms' own strips: between the arc's
    two tangent rays and further from its centre than its radius."""
    cx, cy = MOUTH, 3 + RHO_F
    dx, dy = p[0] - cx, p[1] - cy
    a = math.degrees(math.atan2(dy, dx)) % 360
    return 210 <= a <= 270 and math.hypot(dx, dy) < RHO_F + 3 and math.hypot(dx, dy) > RHO_F - (SIDE - 3) + 1e-9


def inside(p):
    return all(p[0] * math.cos(math.radians(60 * k)) + p[1] * math.sin(math.radians(60 * k)) <= A + 1e-9 for k in range(6))


def rect(origin, yaw, s0, s1, t0, t1):
    """Corners; s runs away from the road along yaw, t across."""
    c, s = math.cos(yaw), math.sin(yaw)
    return [(origin[0] + a * c - b * s, origin[1] + a * s + b * c) for a in (s0, s1) for b in (t0, t1)]


print(f"kerb face radius {RHO_F:.3f}, kerb back {RHO_F - 0.25:.3f}, pavement outer edge (2.05 m wide all round) "
      f"{RHO_F - (SIDE - 3):.3f}, walking band {RHO_F - 2.15:.3f} to {RHO_F - 0.95:.3f}")
print(f"straight pavement per arm side: {MOUTH:.2f} to 11.80 along the arm = {11.8 - MOUTH:.2f} m")
step = 0.005
# Along an arm: the front at |z| = FRONT, the side wall clear of the other arm by `gap`.
for gap, what in ((FRONT, "behind the other arm's building line"), (SIDE, "up to the other arm's pavement")):
    xs = [i * step for i in range(int(14 / step))]
    ok = [x for x in xs if arm_distance((x, FRONT)) >= gap - 1e-9 and inside((x, FRONT + DEPTH))]
    ok = [x for x in ok if not on_pavement((x, FRONT))]
    ok = [x for x in ok if x * math.sin(math.radians(60)) + FRONT * 0.5 >= gap - 1e-9]
    print(f"square to one arm, {what}: x {ok[0]:.2f} to {ok[-1]:.2f}, frontage {ok[-1] - ok[0]:.2f} m")
x0 = (FRONT + DEPTH) / math.tan(math.radians(60))
print(f"a building on each arm of one corner: each has x {x0:.2f} to {2 * A - math.sqrt(3) * (FRONT + DEPTH):.2f} m")
# Across the corner: the rear on the border of the edge between the arms.
for gap, what in ((FRONT, "front corners on the building line"), (SIDE, "front corners at the pavement")):
    w = 0.0
    while all(inside(p) and arm_distance(p) >= gap for p in rect((0, 0), math.radians(60), A - DEPTH, A - 1e-6, -w / 2, w / 2)):
        w += step
    print(f"across the corner, {what}: frontage {w:.2f} m")
for name, w in (("town_shop", 5.4), ("town_house", 6.8)):
    d = min(arm_distance(p) for p in rect((0, 0), math.radians(60), A - DEPTH, A, -w / 2, w / 2))
    e = min(arm_distance(p) for p in rect((0, 0), math.radians(60), A - DEPTH - PROUD, A, -w / 2, w / 2))
    print(f"{name} across the corner: front corners {d - SIDE:+.2f} m from the pavement ({e - SIDE:+.2f} m with a {PROUD} m projection)")
print(f"straight street, for comparison: {2 * (2 * A - math.sqrt(3) * (FRONT + DEPTH)):.2f} m each side at full depth")
