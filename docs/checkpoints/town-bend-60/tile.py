"""Writes handback/town_bend_60.ron: the country tile's edge pieces and car path, and the placement of
_town_bend_sharp.py (WALL, SHOP_X, `lamps`) in the runtime frame. python3 docs/checkpoints/town-bend-60/tile.py"""
import math
import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
src = (ROOT / "scripts/blender/kit/_town_bend_sharp.py").read_text()
WALL = float(re.search(r"^WALL = ([\d.]+)", src, re.M)[1])
SHOP_X = float(re.search(r"^SHOP_X = ([\d.]+)", src, re.M)[1])
LAMP_X, LAMP_D, LAMP_DEG = map(float, re.search(r"^LAMP_X, LAMP_D, LAMP_DEG = ([\d.]+), ([\d.]+), ([\d.]+)", src, re.M).groups())
RHO = 6 * math.tan(math.radians(30))
road = (ROOT / "data/tiles/road_bend_60.ron").read_text()
network = re.search(r"^        \(kind: Road, from: Edge\(0\), to: Edge\(1\), points: .*$", road, re.M)[0]
edges = re.search(r"^    edge_pieces: .*$", road, re.M)[0]


def out(r, deg):
    """Runtime (x, z) at r from the arc's centre, deg from arm 0's outer normal toward arm 1's; and the yaw to face it."""
    a = math.radians(-90 - deg)
    return 6 + r * math.cos(a), RHO + r * math.sin(a), 90 - deg


def across(x, z, yaw):
    """The same place on the other arm (mirrored about the bisector, 30 degrees)."""
    a, r = math.radians(60) - math.atan2(z, x), math.hypot(x, z)
    return r * math.cos(a), r * math.sin(a), 60 - yaw


shop, lamp = (SHOP_X, -WALL, 90.0), (LAMP_X, -LAMP_D, 90.0)
rows = [("town_house", *out(RHO + WALL, 60)), ("town_shop", *shop), ("town_shop", *across(*shop)),
        ("town_lamp", *lamp), ("town_lamp", *across(*lamp)),
        *(("town_lamp", *out(RHO + LAMP_D, 60 + s * LAMP_DEG)) for s in (-1, 1)),
        ("town_lamp", 2 * LAMP_D * math.cos(math.radians(30)), LAMP_D, 210.0)]
heroes = "\n".join(f'            (piece: "{p}", at: ({x:.3f}, {z:.3f}),{" y: 0.2," if p == "town_lamp" else ""} yaw_deg: {yaw % 360:.1f}),'
                   for p, x, z, yaw in rows)
(HERE / "handback/town_bend_60.ron").write_text(f'''// The sharp town bend (P6, owner TWQ1 O1 and TMQ3 O1, 2026-12-27): road_bend_60's road, trimmed stubs and car path with
// a stone pavement on both sides (docs/kit/town-contract.md, "Bends"). The `pavement` markers carry the pavements on to
// a town street, junction or bend (data/sockets.ron). A house stands outside the middle of the bend and a shop toward
// each arm, their front walls {WALL} m from the road's centre line, 5 mm behind the forecourts. Inside the bend the two
// pavements meet and the ground behind them stays meadow. Lamps stand at the kerb. No car destination, so no parking.
(
    id: "town_bend_60",
    biome: Grass,
    base: "meadow_base",
    edges: (
        (kind: Road, lane: Some((offset: 0.0, width: 6.0)), pavement: true),
        (kind: Road, lane: Some((offset: 0.0, width: 6.0)), pavement: true),
        (kind: Grass),
        (kind: Grass),
        (kind: Grass),
        (kind: Grass),
    ),
    center: Some("town_bend_60_center"),
    // The stubs trimmed at the inner bisector, as road_bend_60's.
{edges}
    networks: [
{network}
    ],
    props: (
        hero: [
{heroes}
        ],
    ),
    raisable: true,
)
''')
print(heroes)
