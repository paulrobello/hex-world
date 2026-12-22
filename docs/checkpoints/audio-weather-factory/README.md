# Rain, thunder and factory works: listening list (2026-12-21)

New one-shot cues for P5 precipitation (PQ7 O1, PQ-D O1) and the P6 factory (FQ5 O1), generated with ElevenLabs under the standing approval for new sounds. Every cue below is mastered and passes `make audio-check`, and each provenance records owner approval `pending`. All three pools are held out of play (`OWNER_PENDING_POOLS` in `web/ui/src/audio-mix.ts`) until the owner approves them by ear.

Listen on `assets-source/audio/review.html` (round 10, "new one-shot pools to audition"), or in game with `hexWorld.audio.play("rain-patter")`, `("thunder")` or `("factory-works")`. On-demand play works while a pool is held.

The descriptions come from the prompts and the measured level envelopes, and nobody has listened to the cues yet. Loudness targets are -16 LUFS integrated (±1 LU), with true peak at or under -1 dBTP. The floor is the quietest interior 50 ms window under the loudest, and the owner's criterion requires at least 40 dB.

| Cue | File | What it is | Attempt | LUFS webm / m4a | dBTP webm / m4a | Floor under peak |
|---|---|---|---|---|---|---|
| `rain-patter-1` | `assets/audio/ambience/rain-patter-1.webm` | A soft hush of fine rain on grass that swells over about 2 s and fades. Band-passed 150 Hz-9 kHz and gated. | 109 (retake of 100) | -16.0 / -16.1 | -2.7 / -3.5 | 49.9 dB |
| `rain-patter-2` | `assets/audio/ambience/rain-patter-2.webm` | A light shower on leaves: one soft rush of about 1.5 s that dies away. Band-passed and gated harder (threshold 9 dB under peak). | 110 (retake of 101) | -16.0 / -16.0 | -1.7 / -2.3 | 60.1 dB |
| `thunder-1` | `assets/audio/ambience/thunder-1.webm` | A distant rolling thunderclap over open country: a soft crack and a rumble that decays. High-passed at 30 Hz. | 103 | -16.0 / -16.0 | -1.8 / -2.4 | 43.8 dB |
| `thunder-2` | `assets/audio/ambience/thunder-2.webm` | A far-off growl behind hills that swells and fades over about 4 s, with no crack. Gated so its fade settles. | 104 | -16.0 / -16.0 | -2.0 / -2.3 | 47.1 dB |
| `thunder-3` | `assets/audio/ambience/thunder-3.webm` | A nearer clap with a heavy roll that dies away. | 105 | -16.0 / -16.0 | -1.6 / -2.2 | 56.5 dB |
| `factory-works-1` | `assets/audio/ambience/factory-works-1.webm` | A distant valve's steam hiss. High-passed at 60 Hz. | 106 | -16.0 / -16.1 | -2.0 / -2.4 | 47.0 dB |
| `factory-works-2` | `assets/audio/ambience/factory-works-2.webm` | Two or three muffled machinery clanks, as if a heavy wheel turns once. Gated. | 107 | -16.0 / -16.0 | -1.9 / -2.3 | 71.4 dB |
| `factory-works-3` | `assets/audio/ambience/factory-works-3.webm` | A distant steam engine's slow chuffs winding down. Gated. | 108 | -15.9 / -16.0 | -1.5 / -2.3 | 51.3 dB |

`rain-patter-3` was retired at mastering. Its first take was three loud splats over a steady bed, and its retake was a flat 4.5 s hiss: the continuous noise the owner hears as a fan. See its `retiredNote` in `assets-source/audio/cues.json`.

## How they play once approved

- **Rain** (`rain-patter`): non-positional, on the ambience bus, only while it rains. The rain is the stronger of `play.weather.rain` and `storm`, as the sky draws it. At full rain a patter plays every 4-12 s at level 0.3. A drizzle plays up to about three times rarer and at half the level. While dry the row is disarmed, so the first patter follows the start of the rain.
- **Thunder** (`thunder`): one roll per engine `thunder` event (the start of each storm lightning pulse), played at the flash. It is non-positional, at 0.6 times 0.5-1.0 by the storm, and never repeats the last variant.
- **Factory works** (`factory-works`): positional at a `factory` tile within 3 hex steps of the focus, every 35-90 s, at level 0.2 (softer than the windmill's 0.3).
- **Factory placement** plays the town stinger (`place-stinger-town`, already approved). This change is live now, not held.

## For the owner

1. Approve or reject each pool by ear, or name a single variant to drop.
2. Approve the levels and rates above, or name changes.

Each approved pool comes out of `OWNER_PENDING_POOLS`, and its provenance `approvals.owner` is filled in.

Owner verdict 2026-12-22: every cue approved except `thunder-3` ("thunder3 starts with a funky clicking"), which is retired; the three pools left `OWNER_PENDING_POOLS`. Its round-11 retake, `thunder-4`, is a review candidate in `assets-source/audio/review.html`.
