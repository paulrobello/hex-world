"""Draws over every pass and cascade (as check.mjs counts them) and kit vertices of state dumps.
usage: python3 docs/perf/shared-scatter/draws.py dump.json [...]
"""
import json, sys
for f in sys.argv[1:]:
    d = json.load(open(f))
    dg = d['diag']
    total = sum(p['multidraw_sets'] + p['batchable_bins'] + p['unbatchable'] + p['non_mesh'] for p in dg['passes'])
    by = [f"{p['view']}/{p['phase']}:{p['non_mesh']}" for p in dg['passes']]
    kq = dg.get('kit_queue')
    verts = sum(v['vertices'] for v in kq['views']) if kq else None
    print(f"{f.split('/')[-1]}: tiles {d.get('tiles')} draws {total} kit-verts {verts} {by}")
