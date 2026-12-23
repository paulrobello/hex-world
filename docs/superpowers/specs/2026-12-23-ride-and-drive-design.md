# Ride the train and drive a car (P8)

Owner, 2026-12-23: "Do O3 also add riding the train" (O3: a drive mode on the road network). The choices below are the orchestrator's defaults, open to the owner's change at review.

## Shape

- **A mount inside walk mode, not a new top-level mode.** `WalkSession` gains `mount: Option<Mount>`. It inherits the orbit snapshot and restore, the walker's sky, the lens, the tilt override, saves, photo mode from the eye, the refused build actions and the hidden HUD.
- **E boards and leaves.** `walkKey` already passes E to the engine. While mounted, F and Esc still leave walk mode altogether (losing the pointer lock already does), restoring the orbit camera.
- **The mouse looks.** Look is an offset from the vehicle's yaw, so the view turns with the vehicle. A vehicle's yaw points to the engine end of a train, not its direction of travel.
- **The eye comes from the drawn pose.** It is computed from the same `placed` transform as the drawn vehicle, after the publishers write this frame's poses and before the camera is used, so the body and the view never differ by a frame.
- **Vehicles have no interiors.** The kit cars, engine and carriages are closed shells with glass quads. Views therefore sit on real outside geometry, or just off the shell, and never inside it. Interiors would be new Blender work and are not part of this.

## Phase 1: ride the train

- Board any train vehicle within reach of the walker, standing or moving (a loop with no station may never stop).
- The preferred place is the brake third's open veranda, which has a floor and railings and is in every consist. Early stills on the MiniMac compare it with an engine-side view, and one is chosen from them.
- Leaving puts the walker on standable ground beside the vehicle within a distance limit. Where there is none (viaduct, bridge, tunnel) it is refused with a reason and the ride goes on.
- If the vehicle goes (its track is bulldozed, a world loads), the walker is dismounted to the nearest standable ground.
- No rail simulation change.

## Phase 2: drive a car

- **Lane-bound** (owner, 2026-12-23: "keep the car in its lane"). W is throttle, S brakes, and A and D choose the next exit at a junction. The car is a `traffic::Mover` on a `LanePath`, so the traffic rules see it. Free steering would make it invisible to them.
- **One player car,** outside the car cap, homes and parking. It appears only in a clear gap on the lane nearest the walker and fades out when left. With no player car the simulation's random draws and ids are unchanged.
- **Path.** It always reaches past `LOOK_AHEAD`; a changed choice replans only beyond what is committed. At a dead end the car stops and can turn round.
- **Motion.** Real acceleration and braking up to the caps, not the other cars' instant stops.
- **Every rule applies to it and to others about it:** `follow_caps`, closed crossing holds, `drive_holds` (forecourts).
- **Level crossings.** A player can stop on the deck, which no other car does, and trains do not look for cars. The car must never stand on the deck in front of a train. This blocks shipping.
- **Assets.** Driving requests the `village` pack, or a road-only world shows the placeholder box.

## Both

- Script commands and `state().walk` fields for boarding, leaving, driving input, what E would board and why it was refused. HUD hint text follows them.
- `make ui-schema`, `web/ui/src/bridge.ts`, `docs/agent-operability.md`, `PRD.md` P8.
- Tests: photo mode opened while mounted; a reload while mounted (`camera-pose.ts` restores through `walk_to`, and falls back to the orbit camera where nothing stands).
- The walker's feet follow the vehicle, so the audio focus does too.
- In-engine shots go to the owner before each merge. `make checkall-ci`, `make web-smoke` and `make ui-e2e` run on the MiniMac.

## Not included

Engine and road sounds, a chase camera, vehicle interiors, and P8's close-range LOD0 item.
