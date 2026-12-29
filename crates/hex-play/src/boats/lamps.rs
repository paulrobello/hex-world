//! Boat lamps for the night (owner 2026-12-10: "can you add some lights to the boats for night").
//! Each boat carries a lamp rig built at runtime, as the vehicles' headlights do, so the approved
//! boat pieces stay as they are: tiny unlit lenses and a soft additive glow on the water round the
//! hull. No scene lights but the one in the ship's wheelhouse, and no shadow casting.
//!
//! - **Rowing boat:** a warm lantern on a short post standing on the stern sheets.
//! - **Sailing boat:** a warm white masthead light just forward of the mast truck, a red port and a
//!   green starboard sidelight on the gunwale forward.
//! - **Ship:** a warm white light at each mast top, red and green sidelights on the wheelhouse's
//!   sides, out of the helmsman's sight. The lamp in the wheelhouse is part of the piece, whose glass
//!   glows at night; here is the light it casts ([`CABIN`]). It has no shadows, so a little falls on
//!   the funnel behind the wall.
//!
//! The rig is a child of the boat entity, so it follows the hull's heave, pitch, roll and heel,
//! and it is hidden with the boat (rise, thumbnails, other scenarios: no boat, no rig). It shows
//! when `atmosphere(hour).night` is above [`SHOW_ABOVE`] for every boat, moving, moored or
//! anchored, and the glow grows with that level.
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use hex_render::hooks::{TimeOfDay, atmosphere};

use super::plan::BoatKind;

/// A lamp rig is shown above this night level.
pub const SHOW_ABOVE: f32 = 0.02;
/// The glow's height over the boat's origin (the water at rest): above the damped swell a hull
/// rides over, so the disc does not sink into the surface in patches.
pub const GLOW_Y: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampColour {
    Warm,
    Red,
    Green,
}

/// One lens: its centre in the piece frame (bow +x, up +y, starboard +z), its radius and colour.
pub struct Lamp {
    pub at: Vec3,
    pub radius: f32,
    pub colour: LampColour,
}

/// What a boat's rig is made of.
pub struct LampRig {
    pub lamps: &'static [Lamp],
    /// A lantern post: its foot on the centreline and its height.
    pub post: Option<(Vec3, f32)>,
    /// The glow on the water: centre x, half length, half width and peak alpha.
    pub glow: (f32, f32, f32, f32),
}

/// The lantern on the stern sheets (`boat_rowing.py` `STERN_SHEETS`, 0.27 m up, x -1.62 to -1.25).
const ROWING: LampRig = LampRig {
    lamps: &[Lamp {
        at: Vec3::new(-1.45, 0.94, 0.0),
        radius: 0.075,
        colour: LampColour::Warm,
    }],
    post: Some((Vec3::new(-1.45, 0.27, 0.0), 0.6)),
    glow: (-1.2, 2.6, 2.1, 0.38),
};

/// The masthead light just forward of the mast truck (`boat_sail.py` `MAST_X` 0.9, `MAST_TOP` 6.0)
/// and the sidelights on the gunwale 0.85 m aft of the stem's foot.
const SAILING: LampRig = LampRig {
    lamps: &[
        Lamp {
            at: Vec3::new(0.99, 5.84, 0.0),
            radius: 0.085,
            colour: LampColour::Warm,
        },
        Lamp {
            at: Vec3::new(1.5, 0.76, -0.40),
            radius: 0.06,
            colour: LampColour::Red,
        },
        Lamp {
            at: Vec3::new(1.5, 0.76, 0.40),
            radius: 0.06,
            colour: LampColour::Green,
        },
    ],
    post: None,
    glow: (0.3, 3.8, 2.7, 0.3),
};

/// The mast tops are `anchor-prop-2` and `-3`; the wheelhouse's sides are at z = 1.0
/// (`docs/checkpoints/ship_drifter/handback/hull.json`).
const SHIP: LampRig = LampRig {
    lamps: &[
        Lamp {
            at: Vec3::new(3.87, 8.8, 0.0),
            radius: 0.11,
            colour: LampColour::Warm,
        },
        Lamp {
            at: Vec3::new(-5.87, 7.1, 0.0),
            radius: 0.1,
            colour: LampColour::Warm,
        },
        Lamp {
            at: Vec3::new(-0.2, 2.1, -1.05),
            radius: 0.09,
            colour: LampColour::Red,
        },
        Lamp {
            at: Vec3::new(-0.2, 2.1, 1.05),
            radius: 0.09,
            colour: LampColour::Green,
        },
    ],
    post: None,
    // None: her lamps are high, and light on the water would gild her side under it.
    glow: (0.0, 0.0, 0.0, 0.0),
};

/// The light of the wheelhouse lamp, 0.4 m under its glass (`anchor-prop-5`, over the helmsman's port
/// shoulder), so that it falls on the wheel and the sills and not mostly on the ceiling beside it.
const CABIN: Vec3 = Vec3::new(-1.33, 2.83, -0.42);
/// Its light at full night: lumens, and how far it reaches (m), fading out before the foredeck.
const CABIN_LUMENS: f32 = 20000.0;
const CABIN_RANGE: f32 = 2.4;

/// The rig of a boat kind.
pub fn rig(kind: BoatKind) -> &'static LampRig {
    match kind {
        BoatKind::Rowing => &ROWING,
        BoatKind::Sailing => &SAILING,
        BoatKind::Ship => &SHIP,
    }
}

/// A drawn boat's kind, set when `draw` spawns it (landing stages carry none).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoatHull(pub BoatKind);

/// A boat that has been given its lamp rig, so it is not visited again.
#[derive(Component)]
pub struct BoatLamps;

/// The parent of a boat's lenses, post and glow: hidden by day.
#[derive(Component)]
pub struct BoatLampRig;

/// A rig's glow on the water: scaled by the night level.
#[derive(Component)]
pub struct BoatGlow;

/// The light in the ship's wheelhouse.
#[derive(Component)]
pub struct CabinLight;

/// The shared lamp meshes and materials: every boat of a kind draws the same handles.
#[derive(Resource)]
pub struct BoatLampAssets {
    sphere: Handle<Mesh>,
    post: Handle<Mesh>,
    glow: [Handle<Mesh>; 2],
    warm: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    green: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    glow_mat: Handle<StandardMaterial>,
}

impl BoatLampAssets {
    fn lens(&self, c: LampColour) -> Handle<StandardMaterial> {
        match c {
            LampColour::Warm => self.warm.clone(),
            LampColour::Red => self.red.clone(),
            LampColour::Green => self.green.clone(),
        }
    }

    fn glow(&self, kind: BoatKind) -> Handle<Mesh> {
        self.glow[(kind == BoatKind::Sailing) as usize].clone()
    }
}

impl FromWorld for BoatLampAssets {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let sphere = meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
        let post = meshes.add(Cylinder::new(0.022, 1.0).mesh().resolution(6));
        let glow = [BoatKind::Rowing, BoatKind::Sailing].map(|k| {
            let (_, hl, hw, a) = rig(k).glow;
            meshes.add(glow_mesh(hl, hw, a))
        });
        let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
        let lens = |mats: &mut Assets<StandardMaterial>, c: Color| {
            mats.add(StandardMaterial {
                base_color: c,
                unlit: true,
                ..default()
            })
        };
        Self {
            sphere,
            post,
            glow,
            warm: lens(&mut mats, Color::linear_rgb(2.4, 1.7, 0.8)),
            red: lens(&mut mats, Color::linear_rgb(2.2, 0.12, 0.08)),
            green: lens(&mut mats, Color::linear_rgb(0.12, 1.9, 0.45)),
            wood: mats.add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.13, 0.07),
                perceptual_roughness: 0.8,
                ..default()
            }),
            glow_mat: mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: AlphaMode::Add,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
        }
    }
}

/// A flat ellipse `half_len` by `half_width` at [`GLOW_Y`], warm, `peak` alpha at the centre
/// easing to nothing at the rim (vertex colours; the material is additive).
pub fn glow_mesh(half_len: f32, half_width: f32, peak: f32) -> Mesh {
    const SEGMENTS: u32 = 24;
    const RINGS: [(f32, f32); 2] = [(0.4, 0.55), (1.0, 0.0)];
    let warm = |a: f32| [1.0, 0.72, 0.38, a];
    let mut positions = vec![[0.0, GLOW_Y, 0.0]];
    let mut colours = vec![warm(peak)];
    for (r, a) in RINGS {
        for i in 0..SEGMENTS {
            let t = std::f32::consts::TAU * i as f32 / SEGMENTS as f32;
            positions.push([half_len * r * t.cos(), GLOW_Y, half_width * r * t.sin()]);
            colours.push(warm(peak * a));
        }
    }
    let mut idx = vec![];
    for i in 0..SEGMENTS {
        let j = (i + 1) % SEGMENTS;
        idx.extend([0, 1 + j, 1 + i]);
        let (a0, a1, b0, b1) = (1 + i, 1 + j, 1 + SEGMENTS + i, 1 + SEGMENTS + j);
        idx.extend([a0, a1, b0, b0, a1, b1]);
    }
    let n = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Gives every new boat its rig, hidden.
pub fn attach(
    mut commands: Commands,
    assets: Res<BoatLampAssets>,
    boats: Query<(Entity, &BoatHull, &super::BoatEntity), Without<BoatLamps>>,
) {
    for (e, hull, id) in &boats {
        // From aboard, the flat glow would cut through the floor and the bank alongside.
        let glows = id.0 != super::player::PLAYER_BOAT && hull.0 != BoatKind::Ship;
        let rig = rig(hull.0);
        commands.entity(e).insert(BoatLamps).with_children(|p| {
            p.spawn((BoatLampRig, Transform::IDENTITY, Visibility::Hidden))
                .with_children(|r| {
                    for lamp in rig.lamps {
                        r.spawn((
                            Mesh3d(assets.sphere.clone()),
                            MeshMaterial3d(assets.lens(lamp.colour)),
                            Transform::from_translation(lamp.at)
                                .with_scale(Vec3::splat(lamp.radius)),
                            NotShadowCaster,
                        ));
                    }
                    if let Some((foot, height)) = rig.post {
                        r.spawn((
                            Mesh3d(assets.post.clone()),
                            MeshMaterial3d(assets.wood.clone()),
                            Transform::from_translation(foot + Vec3::Y * height / 2.0)
                                .with_scale(Vec3::new(1.0, height, 1.0)),
                            NotShadowCaster,
                        ));
                    }
                    if hull.0 == BoatKind::Ship {
                        r.spawn((
                            CabinLight,
                            PointLight {
                                color: Color::linear_rgb(1.0, 0.72, 0.4),
                                intensity: 0.0,
                                range: CABIN_RANGE,
                                radius: 0.05,
                                shadow_maps_enabled: false,
                                ..default()
                            },
                            Transform::from_translation(CABIN),
                        ));
                    }
                    if !glows {
                        return;
                    }
                    r.spawn((
                        BoatGlow,
                        Mesh3d(assets.glow(hull.0)),
                        MeshMaterial3d(assets.glow_mat.clone()),
                        Transform::from_xyz(rig.glow.0, 0.0, 0.0).with_scale(Vec3::ZERO),
                        NotShadowCaster,
                    ));
                });
        });
    }
}

/// Shows every rig at the night level and grows its glow with it.
pub fn update(
    tod: Option<Res<TimeOfDay>>,
    mut rigs: Query<(&mut Visibility, &Children), With<BoatLampRig>>,
    mut glows: Query<&mut Transform, With<BoatGlow>>,
    mut cabins: Query<&mut PointLight, With<CabinLight>>,
) {
    if rigs.is_empty() {
        return;
    }
    let hour = tod.map_or_else(|| TimeOfDay::default().hour, |t| t.hour);
    let level = atmosphere(hour).night.clamp(0.0, 1.0);
    let want = if level > SHOW_ABOVE {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (mut visibility, children) in &mut rigs {
        visibility.set_if_neq(want);
        for child in children.iter() {
            if let Ok(mut l) = cabins.get_mut(child) {
                let lumens = CABIN_LUMENS * level;
                if l.intensity != lumens {
                    l.intensity = lumens;
                }
            }
            if let Ok(mut t) = glows.get_mut(child) {
                let s = Vec3::new(level, 1.0, level);
                if t.scale != s {
                    t.scale = s;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::tests as walk_tests;

    /// The hull's lod0 vertices (piece frame; the body node is at identity) with `|x - at| < 0.2` (the loft stations are about 0.28 m apart).
    fn station(kind: BoatKind, x: f32) -> Vec<Vec3> {
        let tris = walk_tests::mesh_tris(kind.piece(), "lod0").expect("lod0");
        tris.iter()
            .flat_map(|(t, _)| t.iter().map(|p| Vec3::from(*p)))
            .filter(|p| (p.x - x).abs() < 0.2)
            .collect()
    }

    fn extent(kind: BoatKind) -> (Vec3, Vec3) {
        let tris = walk_tests::mesh_tris(kind.piece(), "lod0").expect("lod0");
        tris.iter()
            .flat_map(|(t, _)| t.iter().map(|p| Vec3::from(*p)))
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
    }

    /// Every lens and post sits on its hull's lod0 geometry: inside its extent, the sidelights on
    /// the gunwale at their station (port at -z, red; starboard at +z, green), the masthead at
    /// the mast truck, the rowing lantern on its post above the stern sheets.
    #[test]
    fn lamps_sit_on_the_hulls() {
        for kind in [BoatKind::Rowing, BoatKind::Sailing] {
            let (lo, hi) = extent(kind);
            for l in rig(kind).lamps {
                // In plan inside the hull's extent and above the water; heights are checked per
                // lamp below (the rowing lantern stands on its post over the hull).
                let inside = l.at.x - l.radius >= lo.x
                    && l.at.x + l.radius <= hi.x
                    && l.at.z.abs() + l.radius <= hi.z
                    && l.at.y > 0.0
                    && l.at.y < hi.y;
                assert!(inside || (kind == BoatKind::Rowing && l.at.y < hi.y + 0.4));
                assert!(
                    l.at.x > lo.x && l.at.x < hi.x && l.at.z.abs() < hi.z,
                    "{kind:?} {} outside {lo} {hi}",
                    l.at
                );
            }
        }
        // Rowing: the post's foot is on the stern sheets, inside the hull below its sheer there.
        let (foot, height) = ROWING.post.unwrap();
        let st = station(BoatKind::Rowing, foot.x);
        let sheer = st.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let half = st.iter().map(|p| p.z.abs()).fold(0.0, f32::max);
        assert!(foot.y > 0.0 && foot.y < sheer, "foot {foot} sheer {sheer}");
        assert!(foot.z.abs() < half);
        let lantern = ROWING.lamps[0].at;
        assert_eq!((lantern.x, lantern.z), (foot.x, foot.z), "on the post");
        let top = foot.y + height;
        assert!(lantern.y - ROWING.lamps[0].radius <= top + 0.01 && lantern.y > top);
        assert!(top > sheer + 0.2, "the lantern stands clear of the gunwale");
        // Sailing: the masthead within 0.15 m of the mast axis (x 0.9) just under its truck.
        let (_, hi) = extent(BoatKind::Sailing);
        let mast = &SAILING.lamps[0];
        assert_eq!(mast.colour, LampColour::Warm);
        assert!((mast.at.x - 0.9).abs() < 0.15 && mast.at.z == 0.0);
        assert!(
            mast.at.y < hi.y && mast.at.y > hi.y - 0.3,
            "{} top {}",
            mast.at,
            hi.y
        );
        // The sidelights on the gunwale at their station: inside its half breadth, at its sheer.
        for l in &SAILING.lamps[1..] {
            let st = station(BoatKind::Sailing, l.at.x);
            let half = st.iter().map(|p| p.z.abs()).fold(0.0, f32::max);
            let sheer = st
                .iter()
                .filter(|p| p.z.abs() > 0.2)
                .map(|p| p.y)
                .fold(f32::MIN, f32::max);
            assert!(l.at.z.abs() <= half, "{} half breadth {half}", l.at);
            assert!((l.at.y - sheer).abs() < 0.12, "{} sheer {sheer}", l.at);
            match l.colour {
                LampColour::Red => assert!(l.at.z < 0.0, "port is -z"),
                LampColour::Green => assert!(l.at.z > 0.0, "starboard is +z"),
                LampColour::Warm => panic!("a sidelight is red or green"),
            }
        }
    }

    /// The ship's lamps touch her: each lens has some of the mesh within 0.2 m, the sidelights are
    /// outside the wheelhouse's sides and out of the helmsman's eye, and the cabin lamp is behind it.
    #[test]
    fn the_ships_lamps_sit_on_her() {
        let tris = walk_tests::mesh_tris("ship_drifter", "lod0").unwrap();
        let near = |at: Vec3| {
            tris.iter()
                .map(|(t, _)| {
                    let [a, b, c] = t.map(Vec3::from);
                    // Dense enough for the long, thin triangles of the masts and boards.
                    let mut d = f32::MAX;
                    for i in 0..=24 {
                        for j in 0..=24 - i {
                            let (u, v) = (i as f32 / 24.0, j as f32 / 24.0);
                            d = d.min((a + (b - a) * u + (c - a) * v).distance(at));
                        }
                    }
                    d
                })
                .fold(f32::MAX, f32::min)
        };
        let eye = super::super::player::seat(BoatKind::Ship, 1.0);
        for l in SHIP.lamps {
            let d = near(l.at);
            assert!(d < 0.25, "{} hangs {d} m off", l.at);
            match l.colour {
                LampColour::Red => assert!(l.at.z < -1.0),
                LampColour::Green => assert!(l.at.z > 1.0),
                LampColour::Warm => assert_eq!(l.at.z, 0.0),
            }
        }
        assert!(CABIN.x < eye.x - 0.4 && near(CABIN) < 0.45, "by its glass");
    }

    #[test]
    fn the_lamps_are_on_at_night_and_off_at_noon() {
        assert!(atmosphere(21.0).night > 0.9);
        assert!(atmosphere(0.0).night > 0.9);
        assert_eq!(atmosphere(hex_render::hooks::NOON).night, 0.0);
    }

    #[test]
    fn the_glow_fades_to_nothing_at_its_rim() {
        let m = glow_mesh(2.0, 1.0, 0.3);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) =
            m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colours")
        };
        assert_eq!(c[0][3], 0.3);
        assert_eq!(c.last().unwrap()[3], 0.0);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions")
        };
        assert!(p.iter().all(|v| v[1] == GLOW_Y));
        assert!(
            (p.last().unwrap()[0] - 2.0 * (std::f32::consts::TAU * 23.0 / 24.0).cos()).abs() < 1e-5
        );
    }

    fn lamp_app(hour: f32) -> App {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<BoatLampAssets>()
            .insert_resource(TimeOfDay {
                hour,
                ..TimeOfDay::default()
            })
            .add_systems(Update, (attach, update).chain());
        app.world_mut()
            .spawn((super::super::BoatEntity(0), BoatHull(BoatKind::Rowing)));
        app.world_mut()
            .spawn((super::super::BoatEntity(1), BoatHull(BoatKind::Sailing)));
        // A landing stage: a boat entity with no hull.
        app.world_mut().spawn(super::super::BoatEntity(u64::MAX));
        app.update();
        app.update();
        app
    }

    fn rigs(app: &mut App) -> Vec<(Visibility, usize)> {
        let mut q = app
            .world_mut()
            .query_filtered::<(&Visibility, &Children), With<BoatLampRig>>();
        let mut v: Vec<_> = q.iter(app.world()).map(|(v, c)| (*v, c.len())).collect();
        v.sort_by_key(|r| r.1);
        v
    }

    /// At night both boats show their rigs (lantern, post and glow; masthead, two sidelights and
    /// glow) and the glow is full size; the stage gets none. At noon they hide.
    #[test]
    fn the_rigs_follow_the_night() {
        let mut app = lamp_app(21.0);
        assert_eq!(
            rigs(&mut app),
            vec![(Visibility::Inherited, 3), (Visibility::Inherited, 4)]
        );
        let level = atmosphere(21.0).night;
        let mut q = app
            .world_mut()
            .query_filtered::<&Transform, With<BoatGlow>>();
        assert!(q.iter(app.world()).all(|t| t.scale.x == level));
        app.world_mut().resource_mut::<TimeOfDay>().hour = hex_render::hooks::NOON;
        app.update();
        assert!(rigs(&mut app).iter().all(|r| r.0 == Visibility::Hidden));
    }

    #[test]
    fn lamp_meshes_cast_no_shadow_and_share_handles() {
        let mut app = lamp_app(0.0);
        let world = app.world_mut();
        let rows: Vec<(bool, AssetId<Mesh>)> = world
            .query_filtered::<(Has<NotShadowCaster>, &Mesh3d), With<ChildOf>>()
            .iter(world)
            .map(|(n, m)| (n, m.id()))
            .collect();
        assert_eq!(rows.len(), 7);
        assert!(rows.iter().all(|r| r.0));
        let distinct: std::collections::HashSet<_> = rows.iter().map(|r| r.1).collect();
        assert_eq!(distinct.len(), 4, "sphere, post and one glow per kind");
    }
}
