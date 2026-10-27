"""Run on `HEXW_KIT_QUEUE=1` dumps taken with `--kit_ablate shared` (every family drawing on its own).
Draws and wasted vertices of per-view adaptive shared groups, from kit_queue per_draw dumps.
usage: python3 docs/perf/shared-scatter/per-view-merge-model.py C dump.json [...]
A group is (stem, k-th slot of the piece). In each view, a (group, LOD) draws merged when
sum_k n_k (V_group - V_k) <= (members drawn - 1) * C, else member by member.
"""
import json, re, sys
from collections import defaultdict

C = float(sys.argv[1])
SC = re.compile(r"^(tree_forest|tree_oak|sapling_spruce|rock_small|boulder_granite|outcrop_granite|wildflower_clump|wildflower_single|bush_verge|fern_clump|shrub_forest|log_fallen|beach_driftwood|beach_dunegrass|beach_pebbles|river_stones|river_reeds|lily_cluster|reed_bed|seabed_rock|seabed_pebbles|wall_|hedge_)")
def stem(p): return re.sub(r"_[b-e]$", "", p)

for path in sys.argv[2:]:
    d = json.load(open(path))
    q = d["diag"]["kit_queue"]
    passes = d["diag"]["passes"]
    total = sum(p["multidraw_sets"] + p["batchable_bins"] + p["unbatchable"] + p["non_mesh"] for p in passes)
    # slot ordinal within its piece
    slots_of = defaultdict(set)
    verts = {}
    for v in q["views"]:
        for r in v.get("per_draw", []):
            slots_of[r["piece"]].add(r["slot"])
            verts[(r["slot"], r["lod"])] = r["vertices"]
    ordinal = {s: (p, sorted(ss).index(s)) for p, ss in slots_of.items() for s in ss}
    members = defaultdict(set)  # (stem, ord) -> slots
    for s, (p, o) in ordinal.items():
        if SC.match(p):
            members[(stem(p), o)].add(s)
    saved_total = 0
    waste_total = 0
    base_verts = 0
    for v in q["views"]:
        if v["skipped"]:
            continue
        mult = 2 if v["view"] == "main" else 1
        rows = v.get("per_draw", [])
        base_verts += mult * sum(r["instances"] * r["vertices"] for r in rows)
        by = defaultdict(list)
        for r in rows:
            p, o = ordinal[r["slot"]]
            if SC.match(p):
                by[(stem(p), o, r["lod"])].append(r)
        for (st, o, lod), rs in by.items():
            vg = sum(verts.get((s, lod), 0) for s in members[(st, o)])
            w = sum(r["instances"] * (vg - r["vertices"]) for r in rs)
            dsave = len(rs) - 1
            if dsave > 0 and w <= dsave * C:
                saved_total += mult * dsave
                waste_total += mult * w
    print(f"{path.split('/')[-1]:32} C={C:>7.0f}: draws {total} -> {total - saved_total} (-{saved_total}), wasted vertices {waste_total:,} on {base_verts:,} ({100 * waste_total / max(base_verts, 1):.1f}%)")
