# Steer the boats and a ship (P8)

Owner, 2026-12-28: "P8, i want to be able to use boats / ships also". The choices below are the orchestrator's defaults, open to the owner's change at review. It follows `2026-12-23-ride-and-drive-design.md`: a mount inside walk mode, E to board and leave, the mouse looks, the eye on the drawn pose.

## Phase 1: the rowing boat and the sailing boat (no new art)

- **State.** The player's boat is its own resource, not a `BoatPlan` entry: the plan is rebuilt when the view's water changes. A boat taken from the plan is hidden by id. With no player boat, the other boats' draws, ids and motion are unchanged.
- **Getting one.** E takes the boat in reach. With none in reach, at a bank, shore, stage or quay beside deep enough water, E brings one: a rowing boat on a river, a sailing boat on the sea. Only the second boat of each kind moors, so many worlds have none to walk up to.
- **E with several in reach:** train, then a boat in reach, then a car, then a boat brought to the bank. The hint names what E takes.
- **Free steering.** W ahead, S astern, A and D turn, also at rest, so a boat can always get out of a corner. The sails trim themselves and the boat never stalls into the wind.
- **Speed.** The other boats do 1.1 and 2.4 m/s against a 5 m/s walk, so the player's are faster. The values are chosen in play, with the oars' stroke following the speed.
- **Where it goes.** Hull samples (bow, stern, both beams) need water deeper than the draft (0.15 m rowing, 0.32 m sailing) and no collider. It slides along a shore. The map edge and waterfalls stop it.
- **Bridges.** The arch crown is 0.95 m over the water (`_river_bridge.py`), and a seated eye is about 1.05 m. Bridges stop the boats: the player's right at the arch (owner BTQ2 O1), the others short of the tile, as before.
- **Other boats** hold when the player's hull is ahead, and their hulls stop the player.
- **Winter.** The other boats row on through the ice today. To be settled in the build: boarding on a frozen river, and a river that freezes under the player.
- **View.** From the stern, looking forward (`docs/checkpoints/boat-steer/seats.py`): rowing about 1.15 m aft and 1.35 m over the water, sailing beside the tiller. Heave is kept, pitch is damped, roll is 0.
- **Leaving.** E puts the walker on standable ground, a stage or a quay in reach, else says why not. The boat stays until walk mode ends.

Built 2026-12-28; `docs/agent-operability.md` (Steering a boat) has the values. Winter was settled as: the player rows on through the ice, as the other boats do. The sliver was the sea: the boats rode slightly different waves from the drawn ones, and the hull clip was too narrow. Both are fixed.

Found in the seat pictures: a white sliver on the sailing boat's floor, cause not yet known (the water's hull clip is an ellipse smaller than the hull), and the mainsail fills the leeward side of the view.

## Phase 2: a ship

The steam drifter `ship_drifter` (16 m long, draft 1.52 m). Its measurements are in `docs/checkpoints/ship_drifter/handback/hull.json`.

**Where she lies.** At anchor along a beach, bow along the shore, 8 to 10 m out where the sea bed has dropped under her: the nearest to land she floats. Of the beaches with a 9.5 m circle of open water beside her to turn in, clear of river mouths and of every sailing boat's route, she takes the one nearest the world's middle (`ship_berth`). A player on the beach sees a ship with smoking funnel close by, walks towards her, and the hint offers E within 11 m. Facing away from her, the same sand still gives a sailing boat, except right after leaving her. One per world, derived, never saved. A world whose sea is too small has none. She is never brought to the player, as she would end up where she cannot turn.
- *Not chosen:* at the harbour quay, because the basin (6.2 m radius) cannot hold her and outside the breakwater nobody can walk to her. *Not chosen:* called with E from any beach, as the sailing boat is: easier to get, but many beaches have no room for her, so E would often refuse.

**Going ashore.** E puts the player on the nearest ground within 11 m of her side, dry sand first, as if her small boat took them. Nothing shows it. Out of reach the hint says to bring her closer to a beach or quay. She stays where she was left.
- *Not chosen:* a gangway, which only fits a quay deep enough for her, and no tile has one. *Not chosen:* a rowing boat put down beside her: more to see and do, and a second boat to steer and store.

**Handling.** 5.4 m/s ahead in about ten seconds, 1.8 astern, and some fifteen seconds to lose her way. Rudder and engine follow the helm (1.6 s and 2.5 s). At rest she turns at a fifth of her full rate, which she has from 2.5 m/s. She steers by her rail against other hulls and works, and by her waterline and draft against the bottom, so rivers, shallows and the harbour basin stop her.

**What moves.** Wheel and rudder with the helm, the screw with the engine. White water at her stem and sides, the two arms of her bow wave and the wake of her screw, bent along her track, are drawn in the water shader from the first of its hull places, so the uniform keeps its size. Her deck is closed and stands over the swell, so she takes no hull clip (`no_sea_shows_on_the_floor`). Smoke leaves the funnel: a thin thread at anchor, thick and dark at full speed (`boats/smoke.rs`). The train has none to share.

**Light.** Mast-top lamps and side lights as on the boats, without their glow on the water, which gilded her underwater side. The wheelhouse lamp (SDQ2 O1) is over the helmsman's port shoulder: its glass glows at night and a small point light under it reaches 2.4 m, fading out before the foredeck. It casts no shadows, so a little falls on the funnel behind the wall. It is the game's first point light.

**Sounds.** The engine beat is sent as `shipEngine` and routed to the `ship-engine` pool (`ship-engine-2` and `-3`, approved by the owner 2026-12-28). The train's chuff is a recording of an engine passing and does not fit. H at the wheel sends `shipHorn`, routed to the `ship-horn` pool (`ship-horn-1` and `-2`, approved the same day).

## Also

Script commands, `state().walk`, `make ui-schema`, `bridge.ts`, walk hints, oar and sail sounds, lamps, photo mode aboard, reload and world load aboard, `docs/agent-operability.md`, PRD P8, a shots target. The water clips 6 hulls: the player's boat must take a slot without changing the uniform.
