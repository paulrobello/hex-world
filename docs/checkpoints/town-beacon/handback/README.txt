Town beacon handback (town_beacon). Nothing here is applied on the branch.

Land it WITH the crossing tile: `python3 docs/checkpoints/town-beacon/handback/apply.py` from the repo root. It edits
  assets/kit/manifest.json            manifest-piece.json, at the end
  data/pieces.ron                     pieces-town_beacon.ron, at the end of `pieces`
  crates/hex-play/src/walk/tests.rs   the label row ("town_beacon", "lamp")
On its own, without a tile that places the beacon, walk::tests `every_prop_piece_is_classified` fails ("listed but never
placed").

Label: PropLabel::Lamp ("lamp") fits: a click or a bump reports a lamp, which it is. No Rust enum, no TypeScript, no
`make ui-schema`.

Place it (docs/kit/town-contract.md, "Crossing"), as docs/checkpoints/town-beacon/scratch_tile.py does on the street:
  (piece: "town_beacon", at: (-2.65, 3.62), y: 0.2, yaw_deg: 270.0),
  (piece: "town_beacon", at: (2.65, -3.62), y: 0.2, yaw_deg: 90.0),

The night glow is masks B = 0.4, not the contract's 1 (GLOW in scripts/blender/kit/town_beacon.py; rebuild after a
change). In the game: B 0.4 (211, 146, 54), B 0.5 (222, 161, 66), the street lamp (221, 214, 198). B 1 was only
calculated, for a flat amber: (245, 200, 99), a pale gold. The contract's "masks B = 1" line needs the change.
