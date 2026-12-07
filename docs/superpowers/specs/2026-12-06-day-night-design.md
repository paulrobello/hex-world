# Day/night cycle design (P5)

Status: draft for owner approval. Date: 2026-12-06.

## Intent

The owner wants the diorama to move through a day. Time of day is settable by hand, or runs automatically at a selectable speed. At night the map stays readable, moonlight and ambient light carry it, and the moon casts shadows.

## Owner decisions (2026-12-06)

- Time of day can be set directly, or auto-run with a selectable speed.
- Night is dim but readable, never black. Moonlight and ambient lighting are enough to place tiles.
- The moon casts shadows.
- L1: one shadow-casting key light swaps between sun and moon, with a fast but smooth transition.
- S1: baked environment keyframes plus a procedural sky layer.
- Visual work uses Opus 5.5 at high effort. Code uses Sonnet 5.5 at high effort.
- The owner approved creating any new image or model resources this needs.

## Goals

- One `TimeOfDay` resource drives sun, moon, ambient and image-based light, fog, exposure, sky, emissives and headlights.
- Controls: a time slider (the photo panel's disabled Noon slider is enabled), an Auto toggle, and a speed choice. The state is in `window.hexWorld`, saved with the world, and settable by scripts and screenshot targets.
- Dawn and dusk read as warm light with long shadows. Night reads as cool moonlight with lit windows, lamps, tunnel portals and car headlights.
- The moon draws real shadows.

## Non-goals

- Weather, seasons and music stems (other P5 boxes).
- Sky-driven global illumination.
- A second simultaneous shadow caster (option L2, rejected: doubles shadow draws and per-light cull work).

## Anti-goals

- A night where the map cannot be read.
- A visible pop when the key light changes from sun to moon.
- A frame-time regression on large worlds. The 2,066-tile world is the bar.

## Approaches considered

- Lights: L1, one key light that swaps between sun and moon (chosen), against L2, sun and moon both shadowing (rejected on cost).
- Sky: S1, baked keyframes plus a procedural sky layer (chosen), against S2, a fully procedural sky with live environment re-filtering (rejected on web cost and thumb reproducibility).

## Design

### Time model
- `TimeOfDay { hour: f32 (0..24), auto: bool, speed: DaySpeed }`. Speeds are Off and a set of day lengths. The default speed list is my call: 1, 5 and 20 minutes per day.
- Default is noon with Auto off, so existing saves, thumbs and captures stay byte-identical until a user changes it.
- The value is saved in the world file and migrated as a new format version with a fixture.

### Key light handover (L1)
- One directional light with cascaded shadows. By day it follows the sun arc. By night it follows the moon arc.
- The handover happens near the horizon crossing. Both bodies are low and dim there, so the light's intensity goes to a minimum, the direction swaps while it is at that minimum, and intensity ramps back up. The ramp is short (fast) and eased (smooth).
- Shadow culling recomputes only when the key direction has moved past a small angle, not every frame. The angle threshold is tuned by measurement.

### Ambient and sky (S1)
- About four baked environment cubemaps (dawn, noon, dusk, night) as KTX2, blended by time. This changes image-based light intensity and tint through the day.
- A small shader draws the sun disc, moon disc and stars on top, so they stay sharp and move with time.
- Night ambient is tuned so the map reads without the moon. The moon adds shadow definition, not baseline visibility.

### Hooks already in the kit
- Emissive night channel for windows, lamps and headlights.
- Tunnel portal lamp hook, inert until now.
- Time-of-day driving fog and exposure.
- Vehicle headlights are a new runtime element for cars.

### Resources to create (owner approved)
- Four environment cubemaps and a star and moon texture set. Visual work, Opus 5.5 at high effort, through the project's asset gates and provenance.

## Verification
- Unit tests for the time model, handover continuity and save round trip.
- Fixed-time shot rows at dawn, noon, dusk and night, with owner review of in-engine shots before merge.
- MiniMac frame time and draw census on the 2,066-tile world, load guarded, with sun moving and with it parked.
- Thumbs unchanged at the default noon.
- `make checkall-ci` green.

## Left to the builder
- Exact sun and moon arc geometry, the day-length speed list, the handover ramp length, the shadow-recompute angle, and cubemap resolution.

## Open for owner
- None blocking. The speed list, default noon with Auto off, and a save format bump are my calls, marked above.
