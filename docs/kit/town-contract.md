# Town contract (P6)

Shared measurements for the town pieces. Plan and owner answers: `docs/superpowers/specs/2026-12-26-towns-design.md`. References: `assets-source/refs/town_street/`, `assets-source/refs/townsfolk/`. All town pieces are in the `town` pack, which loads the texture sets its own pieces name.

Tile frame, runtime: the road runs along x through edges 0 and 3 (borders at x = ±13.856), y is up, z is across the road. In Blender (x, y, z) a point is runtime (x, z, -y).

## Street

- The road is `scripts/blender/kit/_road.py` `PROFILE`, unchanged. `town_street_center` replaces `road_straight_center` over |x| <= 6, and the derived `road_straight_edge` pieces still draw the road from |x| = 6 to the border.
- **Pavement**, both sides: |z| from 3.25 (the back of the road's kerb) to 5.30, top at y = 0.20 (`KERB_TOP`), flat. It is part of `town_street_center` and runs past the centre piece to |x| = 13.0, above the edge pieces' verge. Its open sides drop below the meadow relief (y <= -0.30). It has no face against the kerb and never lies in the plane of another surface.
- **End:** the outer corner is rounded, radius 1.2 (centre |x| = 11.8, |z| = 4.10), and the end is straight at |x| = 13.0 from |z| = 3.25 to 4.10. The arc has the same vertices in every LOD and in the overlay.
- **Overlay** `town_town_edge`, drawn by each of two neighbouring town tiles in its own frame at edge 0: exactly the pavement area the end leaves out, up to the border at x = 13.856. It never overlaps the pavement. Top y = 0.20. At the border the section is identical and mirror-symmetric about z = 0. It appears only between two town streets.
- Paving joints line up across the border. The kerb stays the road's.
- **Lamp** `town_lamp`: origin on the pavement top (placed at y = 0.20), about 3.4 m tall, base within 0.18 m of the origin, stands at |z| = 3.62. Lamps stand at x = ±6.4.
- **Walking band:** |z| from 3.95 to 5.15, always clear. Door steps, signs and shopfront sills stay at |z| >= 5.30.

## Junction

- `town_junction_center`: `road_junction_center`'s road, unchanged, with pavements. Arms leave through edges 0, 2 and 4, 120 degrees apart. The piece is three-fold symmetric about the centre.
- Every arm's pavement has the street's section and its end: 3.25 to 5.30 from the arm's axis, top y = 0.20, end at 13.0 along the arm with the 1.2 m rounded corner. The overlay `town_town_edge` therefore fits each arm as it is.
- Each of the three corners between two arms is one continuous pavement: the two strips meet on the bisector, which points at the middle of edge 1, 3 or 5. The kerb side follows the road's own kerb there.
- **Forecourt:** the pavement also fills the area between the strips and the corner building's threshold, top y = 0.20, no step.
- **Corner building:** one shop-sized building a corner, centred on the bisector and facing the centre. Its whole footprint, eaves and stacks included, stays inside the tile and at least 5.30 from both arms' axes (threshold) and 5.65 (wall).
- **Walking band** round a corner: 3.95 to 5.15 from the nearer arm's axis, always clear, with the bend eased to a radius of at least 1 m.
- **Lamps:** on the kerb line, 3.62 from an arm's axis, clear of the walking band and of the road.

## Bends

Approved by the owner as the next town tiles (TWQ1 O1 and TMQ3 O1, 2026-12-27). Same references and same pieces as the street and the junction. Both keep the country bend's road, stubs, dashes and car path unchanged (`_road_bend.py`): arc centre C = (6, rho) in the runtime frame, rho = 10.392 m (wide, edges 0 and 2) and 3.464 m (sharp, edges 0 and 1).

- `town_bend_120_center` and `town_bend_60_center`: the road of `road_bend_120_center` and `road_bend_60_center` with a pavement on both sides. The sharp tile keeps `road_bend_60_edge_e0` and `_e1` as its edge pieces.
- Along each arm the pavement has the street's section and end: 3.25 to 5.30 from the arm's axis, top y = 0.20, end at 13.0 with the 1.2 m rounded corner, so `town_town_edge` fits each arm as it is.
- **Wide, inside:** the pavement follows the arc, radii 7.142 down to 5.092 about C. **Wide, outside:** radii 13.642 to 15.692.
- **Sharp, inside:** the two arms' pavements meet on the bisector (30 degrees). The kerb's back turns on a 0.214 m radius about C, 6.714 m from the tile's centre on the bisector, and the paving starts there. The pavements' backs meet 10.6 m from the centre. There is no building: the ground behind stays meadow. **Sharp, outside:** radii 6.714 to 8.764 about C.
- **Forecourt:** as at the junction, paving at y = 0.20 fills the area between the pavement and a building's straight threshold, no step.
- **Walking band:** 3.95 to 5.15 from the road's centre line, on the arms and round both arcs, always clear. On the sharp inside it is 3.95 to 5.15 from the nearer arm's axis, with the lanes turning about one centre 5.25 m from both axes: the shop lane on a 0.35 m radius, as at an open end, and the kerb lane on 1.05 m. A wider turn would leave the paving (`docs/checkpoints/town-bend-60/`).
- **Buildings:** the existing five, each on its own forecourt, fronts facing the road. Threshold at least 5.30 and wall at least 5.65 from the road's centre line everywhere, whole footprint (eaves and stacks included) inside the tile and clear of the others. Wide, inside: one shop, placed as at the junction (front wall 8.105 m from the centre on the bisector). Outside: as many as stand well without crowding, turned to follow the curve.
- **Lamps:** on the kerb line, 3.62 from the road's centre line, clear of the walking band and the road.

## Crossing

Approved by the owner on 2026-12-27 (TCR1 and TCQ1 to TCQ4, all O1). Plan `docs/superpowers/specs/2026-12-27-town-crossings-design.md`, references `assets-source/refs/town_crossing/` (ref-1 the layout, ref-2 the paint and the dropped kerb, ref-3 the beacon's paint and glass only). Everything looks the same turned 180 degrees about the tile's centre.

- `town_crossing_center`: `town_street_center` with the changes below and no others. The section at |x| = 6 and the pavement's ends are the street's, so the edge pieces and `town_town_edge` fit as they are.
- **Bars:** six, painted, each 0.50 wide across the road, centred at z = ±0.5, ±1.5 and ±2.5, over |x| <= 1.5. They follow the road's crown at the dashes' height over it. The centre-line dash at x = 0 is left out; the others stay.
- **Dropped kerb**, both sides: the kerb's top is y = 0.10 over |x| <= 1.9 and rises to 0.20 at |x| = 2.4. Behind it the paving rises from 0.10 at |z| = 3.25 to 0.20 at |z| = 3.90, with the same ramps at its ends. From |z| = 3.90 outward the pavement is the street's, flat at 0.20.
- **Beacon** `town_beacon`: origin on the pavement top (placed at y = 0.20), 2.6 m tall, a globe about 0.30 across, foot within 0.15 of the origin. One a side at (-2.65, 3.62) and (2.65, -3.62). The globe is an emitter at night, a steady amber: masks B = 0.4, since at 1 the tone curve bleaches it to pale gold.
- **Crossing lanes:** x = -0.75 walked from z > 0 to z < 0, and x = 0.75 the other way. Each leaves its kerb lane before the other joins it. The turns between kerb lane and crossing lane have a 0.40 radius. People wait at |z| = 3.55, 0.65 clear of the kerb lane.
- **Cars** hold with their centre 5.2 from x = 0, the nose 1.0 short of the bars.
- **Kept clear:** |x| <= 1.5 from 5.30 to 5.30 across the tile, but for the beacons outside it. Lamps and buildings stand as on the street.

## Buildings

- **Variants** (owner TPQ2 O1, 2026-12-27): `town_shop_sage` (sage-green shopfront), `town_shop_cream` (cream-painted front) and `town_house_mirror` (mirrored left to right). Each has its original's footprint and origin, so it can stand in any of its places (`hero_variants` in `data/pieces.ron`).

- Prop frame as `house_*`: origin at ground level, front door toward runtime +x at yaw 0.
- Depth: front wall at local x = 0, nothing in front of x = +0.35, nothing behind x = -5.8 (eaves and stacks included). The front wall stands at |z| = 5.65 on the tile, so the threshold meets the pavement.
- Frontage, eaves and stacks included: `town_house` (timber frame) 6.8 m, `town_shop` (brick, shopfront) 5.4 m, each centred on local z = 0. Two storeys, ridge about 7 to 8 m.
- The ground between the front wall and the pavement is a stone threshold on the building (top y = 0.20).
- Window glass is an emitter at night (masks B = 1).

## People

- Frame as the farm animals: runtime +z forward, +y up, origin on the ground between the feet. Standing straight, feet together under the hips, arms relaxed at the sides with a small gap to the body.
- **One material slot** `<id>_body`, one mesh per LOD. LOD0 <= 3,000 triangles, LOD1 <= 50 %, LOD2 <= 15 %.
- **TEXCOORD_1 on every primitive of every LOD.** V is the part, `(k + 0.5) / 8`: 0 body, 1 head, 2 left leg, 3 right leg, 4 left arm, 5 right arm, 6 skirt, coat or apron hem that follows both legs, 7 unused. U is the weight of the part's top joint: 0 where it joins the body, rising to 1 within about 6 cm for a limb, and 0 at the waist to 1 at the hem for part 6. A hand in a pocket makes that arm part 0. Body vertices have U = 0. No triangle joins two different limbs, and a limb's top ring is shared with the body at U = 0.
- **Joints turn about the x axis.** The shader bends the knee, elbow and ankle from the vertex's rest height, so a limb needs at least three edge loops at the knee and the elbow and two at the ankle. The hip, knee and ankle pivots lie at z = 0.
- The bake report's `person` block gives `hipY`, `kneeY`, `ankleY`, `shoulderY`, `shoulderZ`, `elbowY`, `height`, all in metres, and `partCodes`.
- **Clothing colour.** masks **B** is 1 on the upper garment and ORM **B** is 1 on the lower garment, 0 elsewhere. On those texels the albedo is a neutral grey of linear mean 0.5 that carries only folds and seams, and the shader multiplies it by twice the palette colour. Skin, hair, hat, shirt and shoes keep their own colour. People are never emitters and never metallic.
- **`MeshTag`:** bits 0-9 gait phase, 10-15 walk weight, 16-19 upper colour, 20-23 lower colour (ten each), 24-31 fade (0 is opaque). 0 is the rest pose in the first colours.
- **First look** `person_cap`: the walker in townsfolk ref-2, first figure in ref-1.
