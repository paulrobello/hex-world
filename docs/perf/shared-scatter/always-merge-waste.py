"""Run on `HEXW_KIT_QUEUE=1` dumps taken with `--kit_ablate shared` (every family drawing on its own).
Vertex work of shared groups from kit_queue per_draw census dumps.
usage: python3 docs/perf/shared-scatter/always-merge-waste.py dump.json [dump.json...]
For each view: today's vertices (instances x own mesh vertices) and, per candidate grouping,
the merged-mesh vertices (instances x sum of the group members' vertices at that LOD).
"""
import json, re, sys
from collections import defaultdict

SCATTER = None

def stem(p):
    return re.sub(r"_[b-e]$", "", p)

def load(path):
    d = json.load(open(path))
    return d["diag"]["kit_queue"]

# vertex count per (piece, slot, lod), over all dumps
dumps = [(p, load(p)) for p in sys.argv[1:]]
verts = {}
for _, q in dumps:
    for v in q["views"]:
        for r in v.get("per_draw", []):
            verts[(r["piece"], r["slot"], r["lod"])] = r["vertices"]

def piece_lod_verts(dq):
    # per piece and lod: sum of the piece's slot meshes (a piece's slots all draw for its instances)
    out = defaultdict(int)
    seen = set()
    for (p, s, l), n in verts.items():
        out[(p, l)] += n
    return out

PV = piece_lod_verts(None)

def candidates(pieces, rule):
    groups = defaultdict(list)
    for p in pieces:
        groups[rule(p)].append(p)
    return groups

SCATTERISH = re.compile(r"^(tree_forest|tree_oak|sapling_spruce|rock_small|boulder_granite|outcrop_granite|wildflower_clump|wildflower_single|bush_verge|fern_clump|shrub_forest|log_fallen|beach_driftwood|beach_dunegrass|beach_pebbles|river_stones|river_reeds|lily_cluster|reed_bed|seabed_rock|seabed_pebbles|wall_|hedge_)")

for path, q in dumps:
    print("==", path)
    for v in q["views"]:
        if v["skipped"]:
            continue
        rows = v.get("per_draw", [])
        today = sum(r["instances"] * r["vertices"] for r in rows)
        # instances per (piece, lod): a piece instance appears once per slot draw, take the max over slots
        inst = defaultdict(int)
        for r in rows:
            inst[(r["piece"], r["lod"])] = max(inst[(r["piece"], r["lod"])], r["instances"])
        sc_today = sum(r["instances"] * r["vertices"] for r in rows if SCATTERISH.match(r["piece"] or ""))
        # stem grouping: an instance of piece p at lod l fetches the sum over the stem's pieces of their lod-l vertices
        stems = defaultdict(set)
        for (p, l) in PV:
            if SCATTERISH.match(p or ""):
                stems[(stem(p), l)].add(p)
        merged = 0
        per_stem = defaultdict(lambda: [0, 0])
        for (p, l), n in inst.items():
            if not SCATTERISH.match(p or ""):
                continue
            own = PV.get((p, l), 0)
            allv = sum(PV.get((m, l), 0) for m in stems[(stem(p), l)])
            merged += n * allv
            per_stem[stem(p)][0] += n * own
            per_stem[stem(p)][1] += n * allv
        print(f"{v['view']:9} draws {v['draws']:4} verts {today:>12,} scatter {sc_today:>12,} merged-by-stem {merged:>12,} (+{merged - sc_today:,}, x{merged / max(sc_today, 1):.2f})")
        for s, (a, b) in sorted(per_stem.items(), key=lambda kv: -kv[1][1]):
            if b > 0.02 * max(merged, 1):
                print(f"      {s:20} {a:>11,} -> {b:>11,} x{b / max(a, 1):.2f}")
