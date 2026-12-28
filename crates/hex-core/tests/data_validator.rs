//! Build-time validator for `data/` (PRD §5.3, plan F1–F4).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use hex_core::SocketKind::{self, *};
use hex_core::{
    BUILTIN_TILES, EdgeProfile, PendingPieces, SOCKETS_RON, Side, TileCatalog, TileDef,
    level_allowed,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog() -> TileCatalog {
    TileCatalog::builtin().unwrap_or_else(|e| panic!("{e}"))
}

fn pending() -> PendingPieces {
    PendingPieces::builtin().unwrap_or_else(|e| panic!("{e}"))
}

/// Piece ids in `assets/kit/manifest.json`. JSON objects and arrays are valid RON maps and lists.
fn manifest_piece_ids() -> BTreeSet<String> {
    let path = repo_root().join("assets/kit/manifest.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let value: ron::Value = ron::from_str(&text).expect("manifest.json parses as a RON value");
    let ron::Value::Map(root) = value else {
        panic!("manifest root is not an object")
    };
    let Some(ron::Value::Seq(pieces)) = root.get(&ron::Value::String("pieces".into())) else {
        panic!("manifest has no pieces list")
    };
    pieces
        .iter()
        .map(|p| match p {
            ron::Value::Map(m) => match m.get(&ron::Value::String("id".into())) {
                Some(ron::Value::String(id)) => id.clone(),
                other => panic!("piece without string id: {other:?}"),
            },
            other => panic!("piece is not an object: {other:?}"),
        })
        .collect()
}

/// Plan F1 with the owner O1 coast corners, the U3 oak split from the forest and the windmill, the
/// farm, the wheat field, the bakery and the rail tiles ahead of P3 (PRD §5.4), the massif (A52) and the
/// single-tile hill and peak (spec 2026-11-13):
/// edges 0..5 for each inventory tile (the centre's, for a footprint tile).
const F1: [(&str, [SocketKind; 6]); 68] = [
    ("meadow", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("forest", [Forest, Forest, Forest, Forest, Forest, Forest]),
    ("oak", [Forest, Forest, Forest, Forest, Forest, Forest]),
    ("windmill", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("farm", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("wheat_field", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("house_cluster", [Road, Grass, Grass, Grass, Grass, Grass]),
    ("bakery", [Road, Grass, Grass, Road, Grass, Grass]),
    ("road_straight", [Road, Grass, Grass, Road, Grass, Grass]),
    ("road_bend_120", [Road, Grass, Road, Grass, Grass, Grass]),
    ("road_bend_60", [Road, Road, Grass, Grass, Grass, Grass]),
    ("road_junction", [Road, Grass, Road, Grass, Road, Grass]),
    ("factory", [Road, Grass, Grass, Road, Grass, Grass]),
    ("town_street", [Road, Grass, Grass, Road, Grass, Grass]),
    ("town_crossing", [Road, Grass, Grass, Road, Grass, Grass]),
    ("town_junction", [Road, Grass, Road, Grass, Road, Grass]),
    ("town_bend_120", [Road, Grass, Road, Grass, Grass, Grass]),
    ("town_bend_60", [Road, Road, Grass, Grass, Grass, Grass]),
    ("desert", [Sand, Sand, Sand, Sand, Sand, Sand]),
    ("tundra", [Snow, Snow, Snow, Snow, Snow, Snow]),
    ("swamp", [Marsh, Marsh, Marsh, Marsh, Marsh, Marsh]),
    ("swamp_pool", [Marsh, Marsh, Marsh, Marsh, Marsh, Marsh]),
    (
        "hillside_000001",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_000011",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_000101",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_000111",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_001001",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_001011",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_001101",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_001111",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_010101",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_010111",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_011011",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    (
        "hillside_011111",
        [Grass, Grass, Grass, Grass, Grass, Grass],
    ),
    ("massif_granite", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("hill_meadow", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("peak_granite", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("crater", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("mountain", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("volcano", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("crater_pool", [Grass, Grass, Grass, Grass, Grass, Grass]),
    ("road_ramp", [Road, Grass, Grass, Road, Grass, Grass]),
    (
        "road_tunnel_portal",
        [Grass, Grass, Grass, Road, Grass, Grass],
    ),
    (
        "rail_tunnel_portal",
        [Grass, Grass, Grass, Rail, Grass, Grass],
    ),
    ("rail_viaduct_l1", [Rail, Grass, Grass, Rail, Grass, Grass]),
    ("rail_viaduct_l2", [Rail, Grass, Grass, Rail, Grass, Grass]),
    ("rail_viaduct_l3", [Rail, Grass, Grass, Rail, Grass, Grass]),
    ("rail_straight", [Rail, Grass, Grass, Rail, Grass, Grass]),
    ("rail_bend_60", [Rail, Rail, Grass, Grass, Grass, Grass]),
    ("rail_bend_120", [Rail, Grass, Rail, Grass, Grass, Grass]),
    ("rail_junction", [Rail, Rail, Grass, Rail, Grass, Grass]),
    ("rail_road_crossing", [Rail, Road, Grass, Rail, Road, Grass]),
    ("rail_station", [Rail, Grass, Grass, Rail, Grass, Grass]),
    ("river_straight", [River, Grass, Grass, River, Grass, Grass]),
    ("river_bend", [River, Grass, River, Grass, Grass, Grass]),
    ("river_bend_60", [River, River, Grass, Grass, Grass, Grass]),
    (
        "river_road_bridge",
        [River, Road, Grass, River, Road, Grass],
    ),
    (
        "river_rail_bridge",
        [River, Rail, Grass, River, Rail, Grass],
    ),
    ("river_spring", [River, Grass, Grass, Grass, Grass, Grass]),
    ("river_fork", [River, Grass, River, Grass, River, Grass]),
    ("beach", [Ocean, Ocean, Beach, Grass, Grass, Beach]),
    ("beach_outer", [Ocean, Ocean, Beach, Grass, Beach, Ocean]),
    ("beach_inner", [Ocean, Beach, Grass, Grass, Grass, Beach]),
    ("lighthouse", [Ocean, Ocean, Beach, Grass, Grass, Beach]),
    ("harbor", [Ocean, Ocean, Beach, Grass, Grass, Beach]),
    ("river_mouth", [Ocean, Ocean, Beach, River, Grass, Beach]),
    ("river_mouth_l", [Ocean, Ocean, Beach, Grass, River, Beach]),
    ("ocean", [Ocean, Ocean, Ocean, Ocean, Ocean, Ocean]),
];

#[test]
fn every_tile_file_parses_and_is_embedded() {
    let dir = repo_root().join("data/tiles");
    let mut on_disk: BTreeSet<String> = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(
            path.extension().and_then(|e| e.to_str()),
            Some("ron"),
            "{path:?}"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let def: TileDef =
            ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let stem = path.file_stem().unwrap().to_str().unwrap();
        assert_eq!(def.id, stem, "{path:?}: id must equal the file name");
        on_disk.insert(stem.to_owned());
    }
    let embedded: BTreeSet<String> = BUILTIN_TILES
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    assert_eq!(
        on_disk, embedded,
        "data/tiles and catalog::BUILTIN_TILES must list the same files"
    );
}

#[test]
fn tile_ids_are_unique_and_rules_hold() {
    let c = TileCatalog::from_ron(SOCKETS_RON, BUILTIN_TILES).unwrap_or_else(|e| panic!("{e}"));
    let ids: BTreeSet<&str> = c.tiles().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), c.tiles().len());
}

#[test]
fn the_f1_tiles_have_exactly_the_f1_edge_kinds() {
    let c = catalog();
    assert_eq!(c.tiles().len(), F1.len());
    for (id, kinds) in F1 {
        let t = c
            .get(id)
            .unwrap_or_else(|| panic!("F1 tile {id} is missing"));
        let got: Vec<SocketKind> = t.edges.iter().map(|e| e.kind).collect();
        assert_eq!(got, kinds, "{id}");
    }
}

/// Owner O1: every beach edge names the side its land is on, looking out across it from its own
/// tile (`Side::Right` is the corner shared with edge `e + 1`). The land corner is shared with a
/// grass, forest or river edge (a river mouth, water contract §3a) and the sea corner with an ocean
/// edge, and every coast tile carries one coastline: one beach edge with the land on its right and
/// one with it on its left.
#[test]
fn every_beach_edge_names_the_side_its_land_is_on() {
    let mut coasts = 0;
    for t in catalog().tiles() {
        let beach: Vec<usize> = (0..6).filter(|&e| t.edges[e].kind == Beach).collect();
        if beach.is_empty() {
            continue;
        }
        coasts += 1;
        let mut rights = 0;
        for &e in &beach {
            let land = t.edges[e]
                .land
                .unwrap_or_else(|| panic!("{} edge {e} has no land side", t.id));
            let (land_edge, sea_edge) = match land {
                Side::Right => ((e + 1) % 6, (e + 5) % 6),
                Side::Left => ((e + 5) % 6, (e + 1) % 6),
            };
            let (l, o) = (t.edges[land_edge].kind, t.edges[sea_edge].kind);
            assert!(
                matches!(l, Grass | Forest | River),
                "{} edge {e}: land on the {land:?} faces edge {land_edge} {l:?}",
                t.id
            );
            assert_eq!(
                o, Ocean,
                "{} edge {e}: sea side faces edge {sea_edge}",
                t.id
            );
            rights += usize::from(land == Side::Right);
        }
        assert_eq!((beach.len(), rights), (2, 1), "{}: one coastline", t.id);
    }
    assert_eq!(
        coasts, 7,
        "beach, beach_outer, beach_inner, lighthouse, harbor, river_mouth and river_mouth_l"
    );
}

#[test]
fn only_hillside_family_edges_leave_flat_zero() {
    for t in catalog().tiles() {
        let family = t.id.starts_with("hillside_")
            || t.id == "road_ramp"
            || t.id == "road_tunnel_portal"
            || t.id == "rail_tunnel_portal";
        for (e, edge) in t.edges.iter().enumerate() {
            if !family {
                assert_eq!(edge.height, 0, "{} edge {e}", t.id);
                assert_eq!(edge.profile, EdgeProfile::Flat, "{} edge {e}", t.id);
            }
        }
        if family {
            assert!(t.is_sloped(), "{} is a family tile but level", t.id);
        }
    }
}

/// A52 Q1 O1, Q2 O1: a footprint tile meets the world through 18 plain outer edges, Grass, Flat and
/// at its own level with no lane, carries no network, and turns through six distinct looks.
#[test]
fn footprint_tiles_have_eighteen_plain_outer_edges() {
    let c = catalog();
    let mega: Vec<&TileDef> = c.tiles().iter().filter(|t| t.is_mega()).collect();
    assert_eq!(
        mega.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["massif_granite", "mountain", "volcano"]
    );
    for t in mega {
        let outer = &t.footprint.as_ref().unwrap().outer;
        assert_eq!(outer.len(), hex_core::footprint::OUTER_EDGES, "{}", t.id);
        for (j, s) in outer.iter().chain(&t.edges).enumerate() {
            assert_eq!(
                (s.kind, s.profile, s.height, s.lane),
                (Grass, EdgeProfile::Flat, 0, None),
                "{} socket {j}",
                t.id
            );
        }
        assert!(t.networks.is_empty() && t.nodes.is_empty(), "{}", t.id);
        assert_eq!(t.look_period, Some(6), "{}", t.id);
        assert!(t.raisable, "{}", t.id);
    }
}

/// Rivers at levels: every river tile but the mouths rises (the rail bridge with the road bridge,
/// RQ7 O2), and a mouth meets the sea, so it stays on the ground.
#[test]
fn river_tiles_rise_and_mouths_stay_on_the_ground() {
    let c = catalog();
    for id in [
        "river_straight",
        "river_bend",
        "river_bend_60",
        "river_fork",
        "river_spring",
        "river_road_bridge",
        "river_rail_bridge",
    ] {
        assert!(level_allowed(c.get(id).unwrap(), 3), "{id}");
    }
    for id in ["river_mouth", "river_mouth_l"] {
        assert!(!c.get(id).unwrap().raisable, "{id}");
    }
}

#[test]
fn hillside_patterns_are_the_twelve_necklaces() {
    let c = catalog();
    let got: Vec<[u8; 6]> = c
        .tiles()
        .iter()
        .filter(|t| t.id.starts_with("hillside_"))
        .map(|t| t.corners(0))
        .collect();
    let canon = |p: [u8; 6]| {
        (0..6)
            .map(|r| (0..6).map(|i| p[(i + r) % 6]).collect::<Vec<_>>())
            .min()
            .unwrap()
    };
    let want: BTreeSet<Vec<u8>> = (1u8..63)
        .map(|n| canon(std::array::from_fn(|i| (n >> i) & 1)))
        .collect();
    assert_eq!(want.len(), 12);
    let have: BTreeSet<Vec<u8>> = got.iter().map(|p| canon(*p)).collect();
    assert_eq!(have, want, "one hillside per necklace");
    assert_eq!(
        got.len(),
        12,
        "no two hillsides are rotations of each other"
    );
    for t in c.tiles().iter().filter(|t| t.id.starts_with("hillside_")) {
        let name: String = t.corners(0).iter().map(|h| h.to_string()).collect();
        assert_eq!(t.id, format!("hillside_{name}"));
        assert_eq!(
            name,
            canon(t.corners(0))
                .iter()
                .map(|h| h.to_string())
                .collect::<String>()
        );
    }
}

#[test]
fn every_lane_edge_has_exactly_one_endpoint_and_none_sit_on_other_edges() {
    let c = catalog();
    for t in c.tiles() {
        assert_eq!(t.validate(c.sockets()), Vec::<String>::new());
    }
}

#[test]
fn every_kit_ref_is_built_or_pending() {
    let c = catalog();
    let built = manifest_piece_ids();
    let pending = pending();
    // Pair edge pieces are generated names (`data/sockets.ron` `pair_edge_pieces`): every name an
    // entry can produce must be built or pending, not just the ones a current tile reaches.
    let pairs = c.sockets().pair_piece_names();
    let missing: Vec<&str> = c
        .kit_refs()
        .into_iter()
        .chain(pairs.iter().map(|r| r.as_str()))
        .filter(|id| !built.contains(*id) && !pending.contains(id))
        .collect();
    assert!(
        missing.is_empty(),
        "kit pieces neither in assets/kit/manifest.json nor data/pending-pieces.ron: {missing:?}"
    );
}

#[test]
fn pair_edge_piece_names_are_checked() {
    let names = catalog().sockets().pair_piece_names();
    let built = manifest_piece_ids();
    assert!(
        !names.is_empty(),
        "data/sockets.ron has no pair_edge_pieces"
    );
    for k in 0..6 {
        let id = format!("forest_forest_edge_e{k}");
        assert!(
            names.iter().any(|n| n.as_str() == id) && built.contains(&id),
            "{id}"
        );
    }
}

#[test]
fn pending_list_is_honest() {
    let c = catalog();
    let built = manifest_piece_ids();
    let pairs = c.sockets().pair_piece_names();
    let referenced: BTreeSet<&str> = c
        .kit_refs()
        .into_iter()
        .chain(pairs.iter().map(|r| r.as_str()))
        .collect();
    let p = pending();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for piece in &p.pieces {
        let id = piece.id.as_str();
        assert!(seen.insert(id), "{id} is pending twice");
        assert!(
            !built.contains(id),
            "{id} is in assets/kit/manifest.json: remove it from data/pending-pieces.ron"
        );
        assert!(
            referenced.contains(id),
            "{id} is pending but no tile references it"
        );
        assert!(
            !piece.delivered_by.trim().is_empty(),
            "{id} must name the stream or card that delivers it"
        );
    }
}

/// `assets/thumbs/manifest.json` `tiles`: each tile id mapped to its image per rotation 0..6.
fn thumbnail_manifest() -> BTreeMap<String, Vec<String>> {
    let path = repo_root().join("assets/thumbs/manifest.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run `make thumbs`)", path.display()));
    let value: ron::Value = ron::from_str(&text).expect("thumbs manifest parses as a RON value");
    let ron::Value::Map(root) = value else {
        panic!("thumbs manifest root is not an object")
    };
    let Some(ron::Value::Map(tiles)) = root.get(&ron::Value::String("tiles".into())) else {
        panic!("thumbs manifest has no tiles object")
    };
    tiles
        .iter()
        .map(|(k, v)| {
            let ron::Value::String(id) = k else {
                panic!("thumbs manifest tile key is not a string: {k:?}")
            };
            let ron::Value::Seq(files) = v else {
                panic!("thumbs manifest {id} is not a list")
            };
            let files = files
                .iter()
                .map(|f| match f {
                    ron::Value::String(f) => f.clone(),
                    other => panic!("thumbs manifest {id} entry is not a string: {other:?}"),
                })
                .collect();
            (id.clone(), files)
        })
        .collect()
}

#[test]
fn thumbnails_are_no_longer_pending() {
    assert_eq!(
        pending().thumbnails,
        None,
        "thumbnails are enforced by every_tile_rotation_has_a_thumbnail: \
         drop the thumbnails entry from data/pending-pieces.ron"
    );
}

/// Tiles built ahead whose thumbnails come from the orchestrator's `make thumbs` run
/// (docs/checkpoints/hill_meadow/integration.md). Once that run lists them, this test fails until
/// they leave this list.
const AWAITING_THUMBNAILS: &[&str] = &[];

/// PRD §5.3: every rotation of every tile has a thumbnail. Rotations may share an image only when
/// their world-edge sockets are equal, and must share one when they are.
#[test]
fn every_tile_rotation_has_a_thumbnail() {
    let c = catalog();
    let dir = repo_root().join("assets/thumbs");
    let manifest = thumbnail_manifest();
    let listed: BTreeSet<&str> = manifest.keys().map(String::as_str).collect();
    let tiles: BTreeSet<&str> = c
        .tiles()
        .iter()
        .map(|t| t.id.as_str())
        .filter(|id| !AWAITING_THUMBNAILS.contains(id))
        .collect();
    assert_eq!(
        listed, tiles,
        "assets/thumbs/manifest.json must list every catalog tile (run `make thumbs`)"
    );
    let mut problems: Vec<String> = vec![];
    for t in c
        .tiles()
        .iter()
        .filter(|t| !AWAITING_THUMBNAILS.contains(&t.id.as_str()))
    {
        let files = &manifest[&t.id];
        if files.len() != 6 {
            problems.push(format!(
                "{}: {} rotations listed, needs 6",
                t.id,
                files.len()
            ));
            continue;
        }
        for (k, f) in files.iter().enumerate() {
            if !dir.join(f).is_file() {
                problems.push(format!(
                    "{} rotation {k}: assets/thumbs/{f} is missing",
                    t.id
                ));
            }
        }
        for a in 0..6u8 {
            for b in a + 1..6 {
                let same_image = files[a as usize] == files[b as usize];
                let same = t.same_orientation(a, b);
                if same_image != same {
                    problems.push(format!(
                        "{}: rotations {a} and {b} {} one image but {} one orientation",
                        t.id,
                        if same_image { "share" } else { "do not share" },
                        if same { "are" } else { "are not" },
                    ));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "tile thumbnails (run `make thumbs`):\n{}",
        problems.join("\n")
    );
}

#[test]
fn start_tile_is_in_the_catalog() {
    assert!(catalog().get(hex_core::START_TILE).is_some());
}

/// PRD §7.1: a tile's parking spots are exactly its centre piece's `anchor-park-<n>` sockets, at
/// the same place and heading. Read from the piece's committed provenance (`sockets`, copied from
/// the export report); kit_gate checks the same against the GLB itself.
#[test]
fn parking_spots_match_the_centre_piece_anchors() {
    let mut problems = vec![];
    let mut checked = 0;
    let cat = catalog();
    for def in cat.tiles() {
        if def.parking.is_empty() {
            continue;
        }
        let Some(center) = &def.center else {
            problems.push(format!("{}: parking without a centre piece", def.id));
            continue;
        };
        let path = repo_root().join(format!(
            "assets-source/kit/{}/provenance.json",
            center.as_str()
        ));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let prov: serde_json::Value = serde_json::from_str(&text).unwrap();
        let anchors: BTreeMap<String, &serde_json::Value> = prov["sockets"]
            .as_array()
            .expect("provenance sockets")
            .iter()
            .filter_map(|s| {
                let name = s["name"].as_str()?;
                name.strip_prefix("anchor-").map(|id| (id.to_owned(), s))
            })
            .filter(|(id, _)| id.starts_with("park-"))
            .collect();
        let spots: BTreeSet<&str> = def.parking.iter().map(|s| s.id.as_str()).collect();
        let names: BTreeSet<&str> = anchors.keys().map(String::as_str).collect();
        if spots != names {
            problems.push(format!(
                "{}: spots {spots:?} differ from {} anchors {names:?}",
                def.id,
                center.as_str()
            ));
        }
        for spot in &def.parking {
            let Some(a) = anchors.get(&spot.id) else {
                continue;
            };
            let p: Vec<f64> = a["position"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            // Runtime (x, y, z); tile-local (x, z).
            let (dx, dz) = (p[0] - f64::from(spot.at[0]), p[2] - f64::from(spot.at[1]));
            if dx.hypot(dz) > 1e-3 {
                problems.push(format!(
                    "{}: {} at {:?}, anchor at ({}, {})",
                    def.id, spot.id, spot.at, p[0], p[2]
                ));
            }
            // The export report's yaw is Blender's: a Blender yaw θ faces runtime (cos θ, -sin θ).
            let blender = a["yaw"].as_f64().unwrap().to_radians();
            let want = f64::from(spot.yaw_deg).to_radians();
            let off = (blender.cos() - want.cos()).hypot(-blender.sin() - want.sin());
            let extra = a["extras"]["heading_deg"].as_f64().unwrap_or(f64::NAN);
            if off > 1e-3 || (extra - f64::from(spot.yaw_deg)).abs() > 1e-3 {
                problems.push(format!(
                    "{}: {} faces {} deg, anchor yaw {} (Blender), heading_deg {extra}",
                    def.id,
                    spot.id,
                    spot.yaw_deg,
                    blender.to_degrees()
                ));
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "no parking spot was checked");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// `data/pieces.ron` (ENH-001) parses, and its piece and part ids and its slot lists are unique, so
/// no lookup silently takes the first of two rows.
#[test]
fn piece_ids_are_unique() {
    let path = repo_root().join("data/pieces.ron");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        hex_core::piece::BUILTIN_PIECES,
        "data/pieces.ron is the embedded copy"
    );
    let table = hex_core::piece::PieceTable::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    let mut problems = vec![];
    let mut seen = BTreeSet::new();
    let ids = table
        .pieces
        .iter()
        .map(|p| p.id.as_str())
        .chain(table.parts.iter().map(|p| p.id.as_str()));
    for id in ids {
        if !seen.insert(id) {
            problems.push(format!("duplicate piece or part id {id}"));
        }
    }
    let mut slots = BTreeSet::new();
    for slot in &table.not_ground {
        if !slots.insert(slot.as_str()) {
            problems.push(format!("duplicate not_ground slot {slot}"));
        }
    }
    let mut cars = BTreeSet::new();
    for slot in &table.car_ground {
        if !cars.insert(slot.as_str()) {
            problems.push(format!("duplicate car_ground slot {slot}"));
        }
    }
    let mut centres = BTreeSet::new();
    for o in &table.centre_obstacles {
        let corners = o.corners.map(|c| c.map(f32::to_bits));
        if !centres.insert((o.centre.as_str(), o.part.as_str(), corners)) {
            problems.push(format!(
                "duplicate centre_obstacles row {} {}",
                o.centre, o.part
            ));
        }
    }
    let mut tiles = BTreeSet::new();
    for o in &table.footprint_obstacles {
        if !tiles.insert(o.tile.as_str()) {
            problems.push(format!("duplicate footprint_obstacles tile {}", o.tile));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The hedgerow oak a `hedge_oak` run carries (`data/pieces.ron` `hedgerow_oak`) is a tree
/// piece of the table.
#[test]
fn the_hedgerow_oak_is_a_tree_piece() {
    let table = hex_core::piece::PieceTable::builtin();
    let oak = table.hedgerow_oak.as_str();
    assert!(
        table.get(oak).is_some(),
        "hedgerow_oak {oak} has no pieces entry"
    );
    assert_eq!(
        table.label(oak),
        Some(hex_core::piece::PropLabel::Tree),
        "hedgerow_oak {oak}"
    );
}

/// Every piece a tile's scatter rule names stands somewhere: its `data/pieces.ron`
/// `floor_slots` list at least one slot. A variant takes its family's list, so its own stays empty.
#[test]
fn every_scatter_piece_has_floor_slots() {
    let table = hex_core::piece::PieceTable::builtin();
    let mut problems = vec![];
    for def in catalog().tiles() {
        for r in &def.props.scatter {
            let piece = r.piece.as_str();
            let family = table.family(piece).unwrap_or(piece);
            if hex_core::piece::builtin_floor_slots(family).is_empty() {
                problems.push(format!(
                    "{}: scatter piece {piece} has no floor_slots",
                    def.id
                ));
            }
        }
    }
    for def in &table.pieces {
        if table.family(&def.id).is_some() && !def.floor_slots.is_empty() {
            problems.push(format!("{}: a scatter variant lists floor_slots", def.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A hero variant is still its piece's family (`data/pieces.ron` `hero_variants`): a house
/// variant is still a house, so parking (`house_` heroes) and walk's `building` label hold for
/// every pick, and a hay variant is still `hay_`.
#[test]
fn variants_keep_their_family() {
    let table = hex_core::piece::PieceTable::builtin();
    for def in &table.pieces {
        let family = def.id.split('_').next().unwrap();
        for v in &def.hero_variants {
            assert!(v.starts_with(&format!("{family}_")), "{v} of {}", def.id);
        }
    }
}
