"""Stone scatter props of the coast (owner 2026-10-26: "scatter type items like rocks and reeds should
not be built into the tile"), in `_water_stones`' stone.

- `beach_pebbles`, `_b`, `_c`: one cluster of 5, 3 or 7 pebbles each (refs/beach ref-1). The scatter
  stands the pivot at the lowest ground within 0.3 m of it, so on a slope the sand under a pebble uphill
  is higher than the pivot: `SEAT` lifts every pebble by the mean of that on the beach's steepest band
  (`BEACH_SLOPE`), the small pebbles lie near the pivot and the big ones outside, and `check_beach`
  holds every pebble to a readable height on flat sand and on that slope at any yaw. Their sides run on
  down for the crater pool's bank (`POOL_SLOPE`), where the same clusters stand.
- `seabed_rock`: one low rock, `seabed_pebbles`: one cluster of six pebbles (refs/ocean ref-1), slots
  `coast_rock` and `coast_pebble`. The play scatter stands them on the contract bed (y = -4.0), so their
  top stays within the ocean floor's 0.10 m upward allowance (docs/kit/water-contract.md §4) at the
  scatter's largest scale (1.15): TOP_MAX_SEABED. They are seen through 2.5 m of moving water, so
  they carry about half the pebbles' triangles.

LOD2 (beyond 400 m, a pebble 0.5-1.2 px) keeps only the largest stones. The collider is LOD0's convex
hull, whose reach the piece's `footprint` in data/pieces.ron pins."""
import math
import random

import _desert as de
import _water_stones as ws
from lib import collider, scene

# The ocean floor's upward allowance (0.10 m) over the scatter's largest scale (1 + 0.15), less 2 mm.
TOP_MAX_SEABED = 0.10 / 1.15 - 0.002
BEACH_SLOPE = 0.09  # hex-play scatter `beach_band`: the bed under the clusters is flatter than this
POOL_SLOPE = 0.26
STAND_RING = 0.3  # hex-play scatter `stand`
SEAT = BEACH_SLOPE * STAND_RING

# piece: (slot, stones, cluster radius, stone half widths, LOD2 keeps the largest n)
SPECS = {
    "beach_pebbles": dict(slot="beach_pebble", n=5, spread=0.33, size=(0.09, 0.18), keep=2),
    "beach_pebbles_b": dict(slot="beach_pebble", n=3, spread=0.33, size=(0.10, 0.17), keep=2),
    "beach_pebbles_c": dict(slot="beach_pebble", n=7, spread=0.40, size=(0.08, 0.16), keep=3),
    "seabed_rock": dict(slot="coast_rock", n=1, spread=0.0, size=(0.44, 0.44), keep=1),
    "seabed_pebbles": dict(slot="coast_pebble", n=6, spread=0.42, size=(0.08, 0.175), keep=2),
}
GRID = {"beach_pebble": ((4, 12), (2, 7), (2, 4)), "coast_rock": ((4, 12), (3, 6), (2, 4)),
        "coast_pebble": ((3, 9), (2, 5), (1, 4))}


def stones(piece: str) -> list[tuple]:
    """Deterministic [(x, y, rx, ry, up, zc, yaw)], largest first."""
    spec = SPECS[piece]
    beach = spec["slot"] == "beach_pebble"
    rng = random.Random(piece)
    sizes = sorted(rng.uniform(*spec["size"]) for _ in range(spec["n"]))
    sizes[-1] = spec["size"][1]
    out = []
    for i, r in enumerate(sizes):
        for _try in range(500):
            if beach:
                ry, up = r * rng.uniform(0.74, 0.9), r * rng.uniform(0.6, 0.75)
                zc = SEAT + 0.3 * up
            else:
                ry, up = r * rng.uniform(0.76, 0.86), min(0.6 * r, TOP_MAX_SEABED / 1.25)
                zc = 0.25 * up
            a = rng.uniform(0, 2 * math.pi)
            d = spec["spread"] * math.sqrt(rng.uniform(0.35 * i / spec["n"], 1.0)) if i else 0.0
            x, y = d * math.cos(a), d * math.sin(a)
            if all(math.hypot(x - s[0], y - s[1]) > r + s[2] + 0.015 for s in out):
                out.append((x, y, r, ry, up, zc, rng.uniform(0, 2 * math.pi)))
                break
        else:
            raise AssertionError(f"{piece}: no room for stone {i}")
    return sorted(out, key=lambda s: -s[2])


def check_beach(piece: str, items: list[tuple]) -> dict:
    """Every pebble shows at least this share of its half height above the sand, flat and at any yaw on the slope."""
    out = {}
    for name, slope in (("flat", 0.0), ("beach", BEACH_SLOPE), ("pool", POOL_SLOPE)):
        out[name] = round(min((zc + up - slope * (math.hypot(x, y) + STAND_RING)) / up for x, y, _, _, up, zc, _ in items), 2)
    assert out["flat"] >= 1.2 and out["beach"] >= 0.7, (piece, out)
    return out


def build(piece: str, generator: str) -> None:
    spec = SPECS[piece]
    slot, beach = spec["slot"], spec["slot"] == "beach_pebble"
    scene.reset_scene(piece)
    items = stones(piece)
    lods = []
    for li, (rings, segs) in enumerate(GRID[slot]):
        mesh = de.Mesh()
        for i, (x, y, rx, ry, up, zc, yaw) in enumerate(items[: spec["keep"] if li == 2 else None]):
            drop = max(POOL_SLOPE * (math.hypot(x, y) + rx - STAND_RING), 0.0) + 0.03 if beach else 0.02
            ws.add(mesh, ws.PEBBLE[i % 3] if beach else ws.SEABED, (x, y, zc), (rx, ry, up, ws.down(zc, drop)), yaw, rings, segs, i)
        lods.append(ws.lod_object(piece, li, mesh, [slot]))
    top = max(v.co.z for o in lods for v in o.data.vertices)
    if not beach:
        assert top <= TOP_MAX_SEABED, (piece, top)
    col = collider.collider_from(lods[0], "hull", f"{piece}_collider")
    ws.finish(piece, generator, lods, col, "hull",
              {"widthsM": [round(2 * s[2], 3) for s in items], "topM": round(top, 4), "lod2Keeps": spec["keep"],
               **({"shownShareOfHalfHeight": check_beach(piece, items)} if beach else {})})
