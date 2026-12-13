# P5 weather: moving clouds and cloud shadows

**Approved scope:** First playable milestone of [P5](../../../PRD.md#p5--atmosphere). Clouds move even with the hour parked. An overhead view sees shadows sweep across kit, grass and water. From walk or photo mode, a cloud passing in front of the sun or moon softly obscures the disc and dims the direct light. Night remains readable and emissive objects stay lit.

## Approach

The baked sky keyframes continue to provide ambient lighting. Sampling those maps for dimming was rejected because their cloud positions repeat with the hour and do not move. A volumetric layer or a cloud-shadow texture would introduce extra passes or bindings. Use a single procedural layer instead, with the same density function for sky opacity, world-space shadows and direct-light occlusion. Match the CPU direct-light sample to the shader field. Do not reduce already-lit water reflections or transmission a second time.

## Constraints

- Bevy `=0.20.1`; native and WebGPU/WASM remain supported.
- No new sampled texture, shadow pass or per-frame pipeline variant. The existing WebGPU limit is 16 sampled textures per shader stage.
- Clear is the default and preserves the existing look and reference thumbnails.
- Cloud drift uses capture-aware game time, not the time-of-day slider or wall time. A held capture fixes the cloud phase.
- Preserve the current sun/moon handover, ambient floor, exposure, emissives and horizon glow. A walk or photo camera must not show a second, baked sun when dynamic clouds are active.
- Verify close and overview performance on the actual 2,066-tile world at 2560×1440 High, with host 1-minute load ≤15 before and after each sample. Record measured cost against PRD §10 and obtain owner review in the local play build.

## Work split

A small renderer-owned weather snapshot is the common interface. Cloud sky and surface receivers can develop in parallel once its shared density and projection functions are defined. Precipitation can design against the same snapshot without editing cloud files. Its particles and accumulation are a separate playable milestone. Seasons, live foliage wind, saves and new UI controls are not in this slice. Provide deterministic script/debug inputs for evidence instead of expanding the player interface.
