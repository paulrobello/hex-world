# Steer the boats and a ship (P8)

Owner, 2026-12-28: "P8, i want to be able to use boats / ships also". The choices below are the orchestrator's defaults, open to the owner's change at review. It follows `2026-12-23-ride-and-drive-design.md`: a mount inside walk mode, E to board and leave, the mouse looks, the eye on the drawn pose.

## Phase 1: the rowing boat and the sailing boat (no new art)

- **State.** The player's boat is its own resource, not a `BoatPlan` entry: the plan is rebuilt when the view's water changes. A boat taken from the plan is hidden by id. With no player boat, the other boats' draws, ids and motion are unchanged.
- **Getting one.** E takes the boat in reach. With none in reach, at a bank, shore, stage or quay beside deep enough water, E brings one: a rowing boat on a river, a sailing boat on the sea. Only the second boat of each kind moors, so many worlds have none to walk up to.
- **E with several in reach:** train, then a boat in reach, then a car, then a boat brought to the bank. The hint names what E takes.
- **Free steering.** W ahead, S astern, A and D turn, also at rest, so a boat can always get out of a corner. The sails trim themselves and the boat never stalls into the wind.
- **Speed.** The other boats do 1.1 and 2.4 m/s against a 5 m/s walk, so the player's are faster. The values are chosen in play, with the oars' stroke following the speed.
- **Where it goes.** Hull samples (bow, stern, both beams) need water deeper than the draft (0.15 m rowing, 0.32 m sailing) and no collider. It slides along a shore. The map edge and waterfalls stop it.
- **Bridges.** The arch crown is 0.95 m over the water (`_river_bridge.py`), and a seated eye is about 1.05 m. Bridges stop the boats, as they do the others.
- **Other boats** hold when the player's hull is ahead, and their hulls stop the player.
- **Winter.** The other boats row on through the ice today. To be settled in the build: boarding on a frozen river, and a river that freezes under the player.
- **View.** From the stern, looking forward (`docs/checkpoints/boat-steer/seats.py`): rowing about 1.15 m aft and 1.35 m over the water, sailing beside the tiller. Heave is kept, pitch is damped, roll is 0.
- **Leaving.** E puts the walker on standable ground, a stage or a quay in reach, else says why not. The boat stays until walk mode ends.

Built 2026-12-28; `docs/agent-operability.md` (Steering a boat) has the values. Winter was settled as: the player rows on through the ice, as the other boats do. The sliver was the sea: the boats rode slightly different waves from the drawn ones, and the hull clip was too narrow. Both are fixed.

Found in the seat pictures: a white sliver on the sailing boat's floor, cause not yet known (the water's hull clip is an ellipse smaller than the hull), and the mainsail fills the leeward side of the view.

## Phase 2: a ship

None exists in the kit. The owner picks from `assets-source/refs/ships/`; nothing is modelled before that. The harbour basin (6.2 m breakwater radius) is too small for one, so it would lie outside.

## Also

Script commands, `state().walk`, `make ui-schema`, `bridge.ts`, walk hints, oar and sail sounds, lamps, photo mode aboard, reload and world load aboard, `docs/agent-operability.md`, PRD P8, a shots target. The water clips 6 hulls: the player's boat must take a slot without changing the uniform.
