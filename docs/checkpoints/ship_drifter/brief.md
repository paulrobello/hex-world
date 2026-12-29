# Brief: `ship_drifter`, the steam drifter (P8)

Goal: the ship the player steers. Owner 2026-12-28: "i want to be able to use boats / ships also", then SHR1 O1. Reference `assets-source/refs/ships/ref-1.jpg` with its `approval.json`. No name or lettering anywhere: the owner was told the bow name goes.

Seen from three places: the wheelhouse (the player's own eye, so the foredeck, hatch, capstan, foremast and rails are within 2 to 9 m the whole time), a shore or another boat at 5 to 40 m, and the play camera.

- **Size.** Hull 16 m, beam about 4.6 m, draft at most 1.6 m (the sea is 2.6 m deep), foremast top about 9 m, funnel top about 6 m. Origin and frame as `boat_sail`: z = 0 is the water at rest, bow +x, pivot mid-hull.
- **Wheelhouse.** The view is from inside it, so it needs a real room: floor, inside walls and ceiling, a ship's wheel and a binnacle or compass, open window holes with no glass in the front and side windows, standing height 1.95 m, and at least 0.5 m clear round an eye 1.65 m over its floor. Front pillars no wider than 0.09 m. Put a `anchor-prop-0` socket (kind "seat") at the eye.
- **Parts.** Node per moving part as `_boat.py` documents: the ship's wheel, the rudder with its propeller. The mizzen sail is furled or set as one still part of the body. An anchor socket at the funnel mouth for smoke, one at each mast top for lamps and gulls, one at the bow for the wash.
- **Rigging.** Few and thin. None may cross the straight-ahead view from the wheel; the derrick stows to one side or fore and aft below eye level. The mast stands on the centreline, so check the view past it.
- **Budget.** Hero kind: LOD0 at most 4,000, LOD1 at most 50%, LOD2 at most 15%. If the room and deck cannot fit in 4,000, stop and hand back a measured options table.
- **Surface.** Read `docs/kit/` and the skill first. The deck, rails and wheelhouse planks are seen from 1 to 3 m, so they carry real maps (albedo, normal, ORM, masks), not flat colour. Propose the texture class that fits.
- **Collider.** A plan outline for the hull that boats steer by, plus the deck height, handed back as numbers.
- **Not in scope.** Steering code, manifest entry, `data/pieces.ron`, smoke, sound: hand back the entries and numbers.
