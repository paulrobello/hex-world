# mountain friction

- 2026-12-21: `_massif.FAN_APEX` is computed at import from the massif's own parameters, and the
  volume cache `_massif._VOLUME` survives `configure()`. A family file has to recompute the apexes
  (`fan_apexes()`) and clear the cache, or it builds the massif's fans and rock. `_hills` and
  `_crater` work round the same two.
- 2026-12-21: `fan_apexes` asserted "gully never meets the grass" on the first form: the rock reached
  the rim on most bearings (foot 26-41 m) with a 1.25 ridge side slope. A numpy heightfield preview
  with bpy stubbed (rays per bearing to the rock foot) found the cone and ridge values in minutes
  before any Blender run; worth keeping as a lib helper.
- 2026-12-21: the masks R channel is only a snow capacity for the runtime winter cover, so a
  permanent cap cannot come from the masks alone: it is baked into albedo and roughness (the
  runtime snow white and roughness) and the masks raise R to 1 and drop G to 0.05 on those texels.
- 2026-12-21: the upper third is steep (face normal z about 0.3), so a ledge band keyed to up-facing
  ground (nz 0.42-0.68) put snow on 0.3% of the high poly. Measure the normal distribution of the
  band first (here nz 0.21-0.35 at the 10th-90th percentile) and key the cap relative to it.
- 2026-12-21: LOD2 missed its 15% ceiling by 15 tris on the first full build (1,539 of 10,160): the
  fixed ring and skirt are 862 tris of LOD2, so the rock share of LOD2 is small and the margin thin.
- 2026-12-21: MiniMac has no `flock`; the kit lock is taken with `lockf -k /tmp/hexw-kit.lock`.
- 2026-12-21: the first form read as a scaly cone, not three ridges. The two minor gullies and a
  4.5 m ridged-noise buttress term made six lobes in the heightfield, and the massif's slab
  settings (2.8-3.2 m seeds, 0.8 m lift) shingle a 61 m form. A top-down hillshade of `M.mass`
  beside the EEVEE top view showed which of the two caused it in one look.
- 2026-12-21: keying the cap on the carved high poly's vertex normals scattered it into specks
  (the facets are steep almost everywhere): 2.4% of vertices, 0.7% of masks texels. Key it on
  `_massif._mass_grad` (the smooth mass) and keep the facet normal as a light edge break.
- 2026-12-21: the concave cone makes "the upper third" by height a small cap round the summit.
  The couloirs need their own, lower snow line (19 m against 30 m for the ledges) to reach
  mid-height as ref-2's do.
- 2026-12-21: a part-covered `snowcap` bakes a grey between rock and snow that reads as neither;
  a hard smoothstep on the final value keeps the cap in sheets.
- 2026-12-21: `kit-provenance` copies approvals.json verbatim into provenance.json, and the kit
  gate rejects a note citing a file that is not committed (a `ref-1..3` range, a sheet not yet
  made). Cite only committed files in a pending note before running provenance.
- 2026-12-21: MiniMac hosts the hex-world and another CI runner. A push's `cargo test --workspace`
  took the load from 6 to 39 during this bake, so kit gates there ran over a load of 15 (not
  timing-sensitive). Captures wait for a quiet window.
- 2026-12-22 (MQ5 O2, wider snow): the numpy heightfield preview (bpy, bmesh, mathutils and its
  submodules, bpy_extras and openvdb stubbed with `MagicMock`, then `configure()` and
  `snow_field` on a 0.25 m grid of the smooth mass) put the old cap at 7.9% of the exposed rock
  by area. One headless Blender run that builds only `rock_high` and scores several parameter
  sets on its vertices (about 1 minute, no bake) put it at 6.9% of the vertices above the grass
  and 4.9% of all vertices. The two agree within 1-4 points on every set, so the preview is good
  for ranking candidates and the Blender run for the number to report. State which denominator
  a share uses: 30% of the high poly is the buried foot, which never takes snow.
- 2026-12-22: the snow thresholds were literals inside `snow_field`. Naming them as module
  constants (`LEDGE_NZ`, `CHUTE_GULLY`, `PATCH`, `STREAK`) let both previews sweep them by
  `setattr` without editing the file per candidate.
- 2026-12-22: lowering the snow line and opening the ledge band alone (SNOW_Z 26, nz 0.2-0.3)
  reached 22% but piled it all in the upper faces (58% at 30-40 m, 3% below 20 m): a white
  summit, not ref-2. The couloir tongues need their own lower line (CHUTE_Z 10) and a wider gully
  window (0.18-0.5) to carry the cap below mid-height, with a stricter patch noise keeping rock
  between the upper fields (44-54% at 30-50 m).
- 2026-12-22: MiniMac's `/Applications/Blender.app` is now 5.3.1 (Homebrew cask); the pinned
  5.2.2 LTS the piece was built with lives at `~/Applications/Blender-5.2.2.app`. Pass
  `BLENDER=~/Applications/Blender-5.2.2.app/Contents/MacOS/Blender` to kit-build, kit-provenance
  and the review stills there, or provenance records another Blender.
- 2026-12-22: in a scratch clone with built but uncommitted artifacts, `git checkout -f` of the
  next bundle reverts them; check out the next commit without `-f` when only docs changed.
- 2026-12-22: the first MQ5 pass (26.9% of the rock above the grass) read right in the EEVEE
  ref-2 view but laid near-solid white sheets on the sunlit upper face at the play camera: the
  share hit its target with 42-53% of the 30-50 m band in snow. Check the per-band shares and the
  play-camera shot, not only the total. The second pass (patch 0.28-0.44, ledge nz 0.24-0.34,
  couloirs from 8 m over gully 0.15-0.45, streak 0.16-0.36) holds 23.1% with 27-35% at 30-50 m
  and 20% below 20 m. One rebuild cycle (build, compress, EEVEE stills) is about 8 minutes on
  the MiniMac.
- 2026-12-22: kit-provenance refuses a generator or helper edited after the build ("changed since
  the build; rebuild first"), comments included. Settle every edit to `_mountain.py` before
  kit-build, or carry the note in integration.md and the approvals note instead.
