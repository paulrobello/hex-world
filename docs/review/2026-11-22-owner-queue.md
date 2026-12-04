# Owner queue, 2026-11-22: rivers and waterfalls at levels

The questions from the draft spec `docs/superpowers/specs/2026-11-22-rivers-at-levels-design.md`. Each one has a recommended option. "Go with the recommendations" answers all of them.


- **RQ1. Default level when a waterfall is possible.** O1: a waterfall counts as a cliff, never picked by default, R/scroll reaches it, as cliffs today. O2: placement prefers continuing the river at its own level but picks a waterfall over a grass cliff. **Recommended: O1.**
- **RQ2. Fall face look.** O1: grey granite ledges in the boulder and massif palette, moss and dark wet streaks, a straight lip. O2: stepped ledges that break the sheet into two or three tiers. O3: a soil and turf bank with exposed roots. **Recommended: O1 for the 4 m drop and O2 for 8 and 12 m, one generator, through reference approval.**
- **RQ3. Rapids.** O1: rivers change level only at waterfalls in this round. O2: also a river ramp tile on the straight-bank hillside, with white water down a 14% channel. **Recommended: O1**, since a ramp is a second river family with its own bed contract.
- **RQ4. Waterfalls into the sea.** O1: rivers reach the sea only through a level-0 mouth, and a waterfall may land on the mouth's river edge. O2: a new sea-cliff tile (raised land meeting ocean at a rock face) with a waterfall straight into the surf. **Recommended: O1 now, O2 as a later card.**
- **RQ5. Sheet look.** O1: a thick, mostly white sheet with streaks, readable from the play camera. O2: a clear, refracting sheet at the lip turning white below. **Recommended: O2 at High and Ultra, O1 at Low and Medium**, chosen from in-engine options as the water foam was (A3).
- **RQ6. Fish at waterfalls.** O1: fish stay in the region on their side. O2: trout sometimes leap a waterfall upstream on a scripted arc between the two regions. **Recommended: O1 now, O2 later.**
- **RQ7. River rail bridge at levels.** O1: it stays at level 0, as the rail-at-levels spec set. O2: it becomes raisable with the road bridge, since raised rail exists. **Recommended: O2.**
- **RQ8. Waterfalls at bridges.** O1: a bridge tile may be the lip or the pool. O2: only the lip (a pool beside the arch is refused). O3: no waterfall on a bridge tile. **Recommended: O1**, checked in engine for the pool beside the arch.
- **RQ9. Plunge pool depth.** O1: no bed change, the pool reads through foam and ripples. O2: new deepened-pool base variants for every river tile a waterfall can land on. **Recommended: O1.**
- **RQ10. Waterfall sound.** O1: a quiet positional loop at each pool, gain by drop, at most two voices near the focus. O2: occasional one-shots (a splash surge), like land ambience. O3: a low loop with occasional surges. **Recommended: O1**, auditioned against the fan-noise concern, with O2 as the fallback.
- **RQ11. Showing flow to the player.** O1: no flow indicator in play (the water's motion shows it), arrows only in the debug overlay. O2: the ghost shows the flow its placement would give. **Recommended: O2**, since the new refusal depends on a direction the player cannot otherwise predict.
- **RQ12. A chain that reverses.** O1: a flat chain with no spring or mouth may reverse when a waterfall is placed at one end, and boats and foam re-derive. O2: once a chain has a direction it never reverses, and placing against it is refused. **Recommended: O1.**


## Answers (owner, 2026-11-22)

"Go with the recommendations": RQ1 O1, RQ2 O1 for the 4 m drop and O2 for 8 and 12 m, RQ3 O1, RQ4 O1 (sea-cliff tile is a later card), RQ5 O2 at High/Ultra and O1 at Low/Medium (picked from in-engine options), RQ6 O1, RQ7 O2, RQ8 O1, RQ9 O1, RQ10 O1 (auditioned, O2 fallback), RQ11 O2, RQ12 O1.

## Waterfall references (2026-11-22)

WF-Q1 to WF-Q4, the fall-face reference picks (answered 2026-11-22: the recommendations): `docs/review/2026-11-22-waterfall-refs.md`, sheet `docs/checkpoints/waterfall/refs-sheet.jpg`.

## Waterfall pieces (2026-11-23)

Textured renders against the approved refs: `docs/checkpoints/waterfall/pieces-vs-refs.jpg` (asset branch `worktree-agent-aa0e20c68ab7cf6f8`, lands with Task 19). The piece is approved from in-engine shots after Task 19, not from these renders.

- **WF-Q5. Texel density floor.** The jointed block relief adds surface area, so at the 1.5 MB per-piece budget LOD0 measures 106, 71 and 60 px/m (l1, l2, l3), against the kit default of 256. O1: accept scoped floors of 100, 70 and 55 for the three faces, seen at play distance. O2: raise the budget for these three pieces to reach about 128 px/m. **Recommended: O1**, decided on the in-engine close-ups.

## Waterfall in engine (2026-12-02, MiniMac Apple M4, c12f49b)

Shots: `docs/checkpoints/waterfall/runtime/high/` and `runtime/low/` (13 each), `ghost/` (3), `staircase/` (11). Agent review findings, being fixed before you approve the look: F1 hard horizontal seam where tiers meet (no ledge or churn, refs ref-4/ref-7 break each tier on rock with white water), F2 foam and mist at the foot weaker than the refs, F3 the lower sheet's foot lands on the dirt bank, F7 slot outlines in the runtime shots (no photo mode). Owner judgement: F4 High and Low look alike below the lip, F5 sawtooth sand edge on river_mouth near the camera, F6 the ghost's fall marker is faint.

- **WF-Q5. Texel density floor** (above): judge on the side boulders in `high/waterfall-0{1,2,3}-*-lip.jpg` and `-pool.jpg`. Recommended: O1.
- **Answered 2026-12-03 ("all waterfall assets approved"):** WF-Q5 O1 (scoped floors 100/70/55 px/m), WF-Q6 O1 (the positional loop as auditioned), and the waterfall_l1/l2/l3 pieces.
- **WF-Q6. Waterfall sound** (by ear): `assets/audio/ambience/waterfall.{webm,m4a}`, RQ10 O1 positional loop at each pool, gain by drop. O2 (occasional splash one-shots) if it reads as fan noise.
- **WF-Q7. Overview draws with falls.** The staircase world's overview is 537 draws (mixed world at that pose 502, the 10 extra flat tiles +25, the falls +10). O1: track it without gating, as A45 O1 did for the 547-draw farms world. O2: hold it to 500 (needs the shared scatter materials card or the far-cascade work). Recommended: O1.
  - **Answered 2026-12-03 ("agreed"): O2.** The 537 figure was stale; the staircase overview is 449 draws after the merged work, so the waterfall world is held to the normal 500-draw overview budget with no extra work.

### Waterfall look fix (2026-12-02, branch `worktree-agent-ae24d798294c0e899`, not merged)

F1, F2, F3 and F7 are fixed on the branch and re-shot on MiniMac (load under 3 throughout, `make thumbs` changed 0 of 249). Each tier now ends in ragged strands on the ledge shelf and the next tier comes over the nose churned white. The sheet narrows from 8 m at the top lip to 6.6/6.0/5.4 m at the foot of a 1/2/3-level fall so its foot lands in water. The plunge pool is centred where the sheet lands, and the waterfall row runs in photo mode. Shots: the branch's `docs/checkpoints/waterfall/runtime/{high,low}/`, `staircase/` and `ghost/`; compare with main's.

- **WF-Q8. Merge the look fix?** O1: merge as shot. O2: revise first. Open points: in the close lip view the ledge churn looks a little blocky and some shelf rock shows between tiers; the pool-ring stones still sit at the seam (4.5 m off the pool centre at a 3-level drop); the kit sockets and spec still say an 8 m sheet at every lip. Recommended: O1, with the stones and spec width as a follow-up.
  - **Answered 2026-12-03: O2, revise first.** F1 still needs fixing: the tiers read as separate stacked curtains (each lower sheet starts with a hard top edge). F2 approved. F3: the foot landing on dirt is fine, but drop the per-tier narrowing (it looks odd), so every tier keeps the 8 m sheet. F7 approved. The off-centre pool stones are fine. Re-judge the ledge churn once F1 is fixed.
  - **Revision 2 (2026-12-03, branch at 3a8fbf3, re-shot on MiniMac):** every tier keeps the 8 m sheet. Each lower tier starts as water on the ledge shelf, under the foot of the tier above, so no tier shows a top edge. Lower tiers now arrive white at High rather than clear below the lip (a reversible change to RQ5 O2, noted in docs/kit/water-contract.md). Open points: each ledge crest is still a fairly even white roll, and from an angle the lower crest's corner shows past the upper sheet's edge. **WF-Q9:** merge as shot (O1), or revise the crest churn first (O2)?
  - **Answered 2026-12-03:** the shots all look good (crest churn and the white lower tiers accepted). One addition before merge: mist at the foot of every tier, not only at the river-level pool.
  - **Ledge mist (2026-12-03, branch 84fbc47..c6b406f, MiniMac):** every tier's foot now has mist, inside the one existing mist draw (staircase overview 449 draws before and after). Over the white sheet it barely shows, reading as a faint softening along each crest plus small wisps on the rock beside it. Review: `docs/checkpoints/waterfall/ledge-mist/*-before-after.jpg` on the branch. **WF-Q10.** O1: accept the subtle mist and merge. O2: a whiter, brighter ledge mist than the pool's, so it shows against the sheet. O3: denser still (risks veiling the fall). **Answered 2026-12-03: O2.** The whiter ledge mist (0f66371) reads as a row of soft white puffs along each crest. Owner 2026-12-03: merge it.


## Far-cascade shadow proxies (2026-12-03, branch `worktree-agent-af0b3ac08fde42d84`, not merged)

O4 as chosen: 169-hex chunks, default `shadow_proxy` 150 m, `off` builds nothing. On the 2,066-tile save: close draws 1,406 to 1,316, overview 941 to 814; web overview frame time -0.40 ms (close and native unchanged); 19.1 MB of proxies, 56 ms native load merge; thumbs 249/249 identical. Shots change 11 pixels (close) and 829 pixels (overview) on far shadow edges, max 16 of 255. Images: the branch's `docs/checkpoints/far-cascade-lod/proxies/close-o4.jpg`, `overview-o4.jpg` and the `*-o4-diff-x32.jpg` difference images. Numbers: the branch's `docs/perf/shadow-proxies-2026-12-02/README.md`.

- **SH-Q1. Merge the shadow proxies at 150 m?** Answered 2026-12-03: O1, merge (the shots look the same; the game targets desktop, so mobile large-world memory is not a concern). O1: merge (after the full gate). O2: merge with the default `off`. O3: don't merge. Recommended: O1 if the far shadow edges look unchanged to you; the gain is modest (13% fewer overview draws, 0.4 ms on the web overview).
