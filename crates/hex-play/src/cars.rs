//! Cars in `scenario=play` (PRD §7.2). `hex-app` runs the simulation and writes the interpolated
//! poses into [`CarsView`]; this module keeps one entity per car id in step with it.
//!
//! Each car is one of three kit pieces (`car_sedan`, `car_van`, `car_pickup`), chosen by the sim
//! from the car's seed ([`CarKind::from_seed`]), and painted at runtime (PRD §6): one model and one
//! material per type, the paint colour picked from [`PALETTE`] by the car's seed and carried as a
//! per-entity [`MeshTag`], which keeps every car of a type and LOD in one instanced batch
//! (`car_material.rs`). Until the kit pieces load (or if they fail) every car draws as the
//! placeholder mesh.
use hex_play_state::locked;
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};

use bevy::{
    asset::UntypedAssetId,
    core_pipeline::core_3d::Opaque3d,
    gltf::{Gltf, GltfMesh},
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems, camera::ExtractedCamera,
        render_phase::ViewBinnedRenderPhases, renderer::RenderDevice, settings::WgpuFeatures,
        view::ExtractedView,
    },
};
use hex_assets::{KitManifest, TextureFamily, parse_manifest, select_family};

use crate::{
    drive::PLAYER_ID,
    play::packs::{PackState, PlayPacks},
    walk::WalkGround,
};
use hex_render::{
    ActiveScenario, Scenario, SceneEntity,
    car_material::{CarMaterial, build_material},
    config::RenderConfig,
    kit_material::slot_requests,
    kit_runtime::MANIFEST,
    scene::{Lod, lod_range},
};

/// Placeholder car size in metres: length along +x (the driving direction), height, width.
pub const CAR_SIZE: Vec3 = Vec3::new(4.2, 1.5, 1.8);

/// Road crown height: `BED_TOP` 0.08 + `CROWN` 0.03 in `scripts/blender/kit/_road.py`. The floor a
/// car rides at: where the kit ground rises above it (a level crossing's ramps and deck, a raised
/// bridge) the car follows the ground instead ([`grounded_transform`]).
pub const ROAD_SURFACE_Y: f32 = 0.11;

/// Half the length (m) of road a tyre rests on, either side of its axle: a wheel stands on the
/// higher of two ground samples 8 cm apart, so it bridges the 6 cm flangeway beside a crossing's
/// rail (`FLANGE` in `scripts/blender/kit/_rail_crossing.py`) instead of dropping into it.
pub const TYRE_HALF_SPAN: f32 = 0.04;

/// The three car body types (owner, 2026-10-13), one kit piece each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CarKind {
    #[default]
    Sedan,
    Van,
    Pickup,
}

impl CarKind {
    pub const ALL: [CarKind; 3] = [CarKind::Sedan, CarKind::Van, CarKind::Pickup];

    pub fn piece(self) -> &'static str {
        match self {
            CarKind::Sedan => "car_sedan",
            CarKind::Van => "car_van",
            CarKind::Pickup => "car_pickup",
        }
    }

    /// Front and rear axle positions (m along +x from the origin): `axles` in
    /// `scripts/blender/kit/car_<kind>.py`.
    pub fn axles(self) -> (f32, f32) {
        match self {
            CarKind::Sedan => (1.27, -1.28),
            CarKind::Van => (1.55, -1.45),
            CarKind::Pickup => (1.45, -1.35),
        }
    }

    /// The body type for a car seed: half sedans, a quarter each vans and pickups.
    pub fn from_seed(seed: u64) -> Self {
        match mix(seed ^ 0x6b69_6e64) % 4 {
            0 | 1 => CarKind::Sedan,
            2 => CarKind::Van,
            _ => CarKind::Pickup,
        }
    }
}

/// Curated paint colours (sRGB): stylized-real car paints, muted enough for the diorama.
pub const PALETTE: [[u8; 3]; 12] = [
    [0xe9, 0xe8, 0xe3], // white
    [0xa9, 0xad, 0xb0], // silver
    [0x4a, 0x4e, 0x54], // graphite
    [0x1b, 0x1c, 0x1f], // black
    [0xa3, 0x20, 0x1c], // red
    [0x23, 0x46, 0x7a], // blue
    [0x3f, 0x7f, 0x8c], // teal
    [0x2e, 0x51, 0x37], // green
    [0xd9, 0xa7, 0x2a], // yellow
    [0xc8, 0x62, 0x2a], // orange
    [0xcd, 0xbf, 0x9c], // beige
    [0x6b, 0x24, 0x30], // maroon
];

/// splitmix64: a well-mixed hash of a seed.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The paint colour for a car seed.
pub fn paint_for(seed: u64) -> [u8; 3] {
    PALETTE[(mix(seed ^ 0x0070_6169_6e74) % PALETTE.len() as u64) as usize]
}

/// The names of [`PALETTE`]'s paints, in its order.
pub const PAINT_NAMES: [&str; PALETTE.len()] = [
    "white", "silver", "graphite", "black", "red", "blue", "teal", "green", "yellow", "orange",
    "beige", "maroon",
];

/// The paint of the car the player drives, as an index of [`PALETTE`]; blue until they pick one.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerPaint(pub usize);

impl Default for PlayerPaint {
    fn default() -> Self {
        Self(5)
    }
}

impl PlayerPaint {
    pub fn named(name: &str) -> Option<Self> {
        PAINT_NAMES.iter().position(|n| *n == name).map(Self)
    }

    pub fn name(self) -> &'static str {
        PAINT_NAMES[self.0 % PALETTE.len()]
    }

    pub fn next(self) -> Self {
        Self((self.0 + 1) % PALETTE.len())
    }

    fn colour(self) -> [u8; 3] {
        PALETTE[self.0 % PALETTE.len()]
    }
}

/// The [`MeshTag`] value for a paint colour: sRGB8 packed 0xBBGGRR (`unpack4x8unorm` in the shader).
pub fn paint_tag([r, g, b]: [u8; 3]) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// [`paint_tag`] with a fading car's transparency in the top byte (0 opaque, 255 gone), which the
/// shader turns into the alpha of the car's blended material.
pub fn fade_tag(paint: [u8; 3], opacity: f32) -> u32 {
    let fade = ((1.0 - opacity.clamp(0.0, 1.0)) * 255.0).round() as u32;
    paint_tag(paint) | (fade << 24)
}

/// One car's pose between the last two sim ticks, in world XZ metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarPose {
    /// The sim's car id; ids are never reused. Also the car's seed for its paint colour.
    pub id: u64,
    /// The body type the sim assigned this car.
    pub kind: CarKind,
    pub pos: [f32; 2],
    /// Heading in radians from +x toward +z (`hex_sim::Pose::yaw`).
    pub yaw: f32,
    /// 1 for a car in the world, falling to 0 as a car over a lowered cap fades out (PRD §7.2).
    pub opacity: f32,
    /// How lit the car's headlights are: 0 in daylight in the open, 1 inside a tunnel (P4), and
    /// the day and night cycle (P5) raises it at night.
    pub lamps: f32,
}

/// The cars to draw, written by `hex-app` every frame while any car exists.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CarsView {
    pub cars: Vec<CarPose>,
}

/// A drawn car, tagged with its sim id.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayCar(pub u64);

/// A car drawn with the placeholder mesh; respawned once the kit pieces are ready.
#[derive(Component)]
pub struct CarPlaceholder;

/// The placeholder mesh and material, drawn until the car kit pieces are ready.
#[derive(Resource, Clone)]
pub struct CarAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

impl FromWorld for CarAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(car_mesh());
        // Vertex colours carry the body, roof and tyre colours.
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.55,
                ..default()
            });
        Self { mesh, material }
    }
}

/// One drawable part of a car kit piece: a primitive of one LOD with its slot's material.
#[derive(Clone)]
pub struct CarPart {
    pub lod: usize,
    pub mesh: Handle<Mesh>,
    pub material: Handle<CarMaterial>,
    /// The slot's material with alpha blending, drawn while the car fades out.
    pub fading: Handle<CarMaterial>,
}

/// A kit car's part: the opaque and fading materials it swaps between.
#[derive(Component, Clone)]
pub struct CarPartMaterials {
    pub opaque: Handle<CarMaterial>,
    pub fading: Handle<CarMaterial>,
}

/// Below this opacity a fading car stops casting its shadow: a shadow map cannot fade, and a full
/// shadow left under a car that is nearly gone reads as a dark smudge on the road.
pub(crate) const SHADOW_OPACITY: f32 = 0.5;

/// The opacity a kit car's parts were last drawn at.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CarOpacity(pub f32);

/// The car kit pieces, loaded with the village pack in the play scenario.
#[derive(Resource, Default)]
pub enum CarKit {
    #[default]
    Idle,
    Loading {
        manifest: KitManifest,
        items: Vec<(CarKind, Handle<Gltf>)>,
        family: TextureFamily,
    },
    Ready(HashMap<CarKind, Vec<CarPart>>),
}

/// Car mesh ids and labels, for the render-world batch census.
static CAR_MESHES: Mutex<Vec<(UntypedAssetId, String)>> = Mutex::new(Vec::new());

pub struct CarsPlugin;

impl Plugin for CarsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<CarMaterial>::default())
            .init_resource::<CarsView>()
            .init_resource::<CarAssets>()
            .init_resource::<CarKit>()
            .init_resource::<PlayerPaint>()
            .add_systems(Update, (start_kit, finish_kit, census).chain())
            .add_systems(
                PostUpdate,
                sync.before(bevy::transform::TransformSystems::Propagate),
            );
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(
                Render,
                census_bins
                    .after(RenderSystems::PrepareBindGroups)
                    .before(RenderSystems::Render),
            );
        }
    }
}

/// The pack the car pieces stream in: cars only drive between houses, so they load with them.
pub const CAR_PACK: &str = "village";

/// Starts loading the three car pieces once the play scenario has requested the village pack, so
/// they never count toward the initial download.
pub fn start_kit(
    mut kit: ResMut<CarKit>,
    active: Res<ActiveScenario>,
    device: Option<Res<RenderDevice>>,
    server: Res<AssetServer>,
    packs: Option<Res<PlayPacks>>,
) {
    let (Scenario::Play, CarKit::Idle, Some(device)) = (active.0, &*kit, device) else {
        return;
    };
    if packs
        .and_then(|p| p.state(CAR_PACK))
        .is_none_or(|s| s == PackState::Idle)
    {
        return;
    }
    let f = device.features();
    let family = select_family(
        f.contains(WgpuFeatures::TEXTURE_COMPRESSION_BC),
        f.contains(WgpuFeatures::TEXTURE_COMPRESSION_ASTC),
    );
    let manifest = match parse_manifest(MANIFEST) {
        Ok(m) => m,
        Err(e) => {
            warn!("cars: {e}, drawing placeholders");
            *kit = CarKit::Ready(HashMap::new());
            return;
        }
    };
    let items = CarKind::ALL
        .iter()
        .filter_map(|k| {
            let e = manifest.pieces.iter().find(|e| e.id == k.piece())?;
            Some((*k, server.load(format!("kit://{}", e.glb))))
        })
        .collect();
    *kit = CarKit::Loading {
        manifest,
        items,
        family,
    };
}

/// Builds each loaded car piece's parts: every primitive of `<id>_lod{0,1,2}` with its slot's
/// [`CarMaterial`] (one material per slot, shared by every car of the type).
pub fn finish_kit(
    mut kit: ResMut<CarKit>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    mut materials: ResMut<Assets<CarMaterial>>,
    config: Res<RenderConfig>,
) {
    let CarKit::Loading {
        manifest,
        items,
        family,
    } = &*kit
    else {
        return;
    };
    let failed = |h: &Handle<Gltf>| {
        server.load_state(h).is_failed() || server.recursive_dependency_load_state(h).is_failed()
    };
    if items
        .iter()
        .any(|(_, h)| !server.is_loaded_with_dependencies(h) && !failed(h))
    {
        return;
    }
    let mut ready = HashMap::new();
    let mut labels = vec![];
    for (kind, h) in items {
        let id = kind.piece();
        let (Some(g), Some(entry)) = (
            gltfs.get(h).filter(|_| !failed(h)),
            manifest.pieces.iter().find(|e| e.id == id),
        ) else {
            warn!("cars: {id} failed to load, drawn as the placeholder");
            continue;
        };
        let mut parts = vec![];
        type Mats = Option<(Handle<CarMaterial>, Handle<CarMaterial>)>;
        let mut by_slot: HashMap<String, Mats> = HashMap::new();
        for lod in 0..3usize {
            let Some(gm) = g
                .named_meshes
                .get(format!("{id}_lod{lod}").as_str())
                .and_then(|mh| gltf_meshes.get(mh))
            else {
                warn!("cars: {id} has no {id}_lod{lod}");
                continue;
            };
            for prim in &gm.primitives {
                let slot_name = prim
                    .material
                    .as_ref()
                    .and_then(|mh| {
                        g.named_materials
                            .iter()
                            .find(|(_, v)| *v == mh)
                            .map(|(k, _)| k.to_string())
                    })
                    .unwrap_or_default();
                let Some(slot) = entry.slots.get(&slot_name) else {
                    warn!("cars: {id} material {slot_name} has no manifest slot");
                    continue;
                };
                let mat = by_slot
                    .entry(slot_name.clone())
                    .or_insert_with(|| match slot_requests(manifest, entry, slot, *family) {
                        Ok(r) => {
                            let opaque = build_material(&server, slot, &r, config.kit_hooks);
                            let mut fading = opaque.clone();
                            fading.base.alpha_mode = AlphaMode::Blend;
                            Some((materials.add(opaque), materials.add(fading)))
                        }
                        Err(e) => {
                            warn!("cars: {e}, slot {slot_name} skipped");
                            None
                        }
                    })
                    .clone();
                if let Some((material, fading)) = mat {
                    labels.push((prim.mesh.id().untyped(), format!("{slot_name}@lod{lod}")));
                    parts.push(CarPart {
                        lod,
                        mesh: prim.mesh.clone(),
                        material,
                        fading,
                    });
                }
            }
        }
        if !parts.is_empty() {
            ready.insert(*kind, parts);
        }
    }
    let mut kinds: Vec<_> = ready.keys().map(|k| k.piece()).collect();
    kinds.sort();
    info!("cars: kit car pieces ready: {kinds:?}");
    *locked(&CAR_MESHES) = labels;
    *kit = CarKit::Ready(ready);
}

fn part(size: Vec3, center: Vec3, color: Color) -> Mesh {
    let c = color.to_linear();
    let mesh =
        Mesh::from(Cuboid::from_size(size)).transformed_by(Transform::from_translation(center));
    let n = mesh.count_vertices();
    mesh.with_inserted_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![[c.red, c.green, c.blue, 1.0]; n],
    )
}

/// A low-poly placeholder car facing +x with its wheels on y = 0: a neutral body, a darker cabin
/// and roof, and four dark wheels, [`CAR_SIZE`] overall.
pub fn car_mesh() -> Mesh {
    let [len, height, width] = CAR_SIZE.to_array();
    let body = Color::srgb(0.80, 0.78, 0.74);
    let roof = Color::srgb(0.20, 0.22, 0.26);
    let tyre = Color::srgb(0.06, 0.06, 0.07);
    let (wheel, sill, belt) = (0.62, 0.28, 0.90);
    let mut mesh = part(
        Vec3::new(len, belt - sill, width),
        Vec3::new(0.0, (sill + belt) / 2.0, 0.0),
        body,
    );
    let cabin = part(
        Vec3::new(len * 0.55, height - belt, width * 0.9),
        Vec3::new(-0.25, (belt + height) / 2.0, 0.0),
        roof,
    );
    mesh.merge(&cabin).expect("same attributes");
    for x in [-1.35, 1.35] {
        for z in [-1.0, 1.0] {
            let w = part(
                Vec3::new(wheel, wheel, 0.28),
                Vec3::new(x, wheel / 2.0, z * (width / 2.0 - 0.14)),
                tyre,
            );
            mesh.merge(&w).expect("same attributes");
        }
    }
    mesh
}

/// A car standing on the road crown at `p`, its +x along the heading.
pub fn car_transform(p: &CarPose) -> Transform {
    // Bevy turns +x toward -z for a positive angle about +Y, so the yaw (+x toward +z) is negated.
    Transform::from_xyz(p.pos[0], ROAD_SURFACE_Y, p.pos[1])
        .with_rotation(Quat::from_rotation_y(-p.yaw))
}

/// A car standing on the ground `wheel_y` gives under world XZ, its +x along the heading: each
/// axle rests on the higher ground its tyre spans ([`TYRE_HALF_SPAN`]) and the body pitches about
/// its width so both axles touch, front and back. On level ground this is [`car_transform`].
pub fn grounded_transform(p: &CarPose, wheel_y: impl Fn(Vec2) -> f32) -> Transform {
    let (front, rear) = p.kind.axles();
    let pos = Vec2::from(p.pos);
    let dir = Vec2::new(p.yaw.cos(), p.yaw.sin());
    let tyre = |x: f32| {
        wheel_y(pos + dir * (x - TYRE_HALF_SPAN)).max(wheel_y(pos + dir * (x + TYRE_HALF_SPAN)))
    };
    let (hf, hr) = (tyre(front), tyre(rear));
    // Pitching by asin(rise / wheelbase) lifts the front axle exactly by the rise.
    let slope = (hf - hr) / (front - rear);
    Transform::from_xyz(p.pos[0], hr - rear * slope, p.pos[1]).with_rotation(
        Quat::from_rotation_y(-p.yaw) * Quat::from_rotation_z(slope.clamp(-1.0, 1.0).asin()),
    )
}

/// Where a car stands on the play `ground` ([`grounded_transform`] on [`WalkGround::ride_car`]:
/// the road crown over each tile's level, so it pitches on the road ramp), or on the level-0
/// road crown without one.
pub fn placed(ground: Option<&WalkGround>, p: &CarPose) -> Transform {
    let centre = Vec2::from(p.pos);
    grounded_transform(p, |q| {
        ground.map_or(ROAD_SURFACE_Y, |g| g.ride_car(q, ROAD_SURFACE_Y, centre))
    })
}

/// The placeholder body cannot fade: it hides while its car is fully transparent (in a tunnel).
fn placeholder_visibility(opacity: f32) -> Visibility {
    if opacity <= 0.0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    }
}

/// Spawns, moves and despawns car entities to match [`CarsView`] by car id. Outside the play
/// scenario every car entity goes. Cars are `SceneEntity`s, so a scenario switch also removes
/// them, and this respawns whatever the view still holds. A kit car is a parent with the pose and
/// one child per part (slot x LOD), every child tagged with the car's paint colour. Each car stands
/// on the play ground ([`placed`], four lookups per car per frame) where `hex-app` keeps
/// one, else on the road crown. A kit car fading out over a lowered cap (opacity under 1) draws
/// its parts with their blended materials, its transparency in the `MeshTag`'s top byte; the
/// placeholder does not fade and hides at opacity 0.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    view: Res<CarsView>,
    assets: Res<CarAssets>,
    kit: Res<CarKit>,
    ground: Option<Res<WalkGround>>,
    player: Option<Res<PlayerPaint>>,
    mut cars: Query<(
        Entity,
        &PlayCar,
        &mut Transform,
        Has<CarPlaceholder>,
        Option<&mut CarOpacity>,
        Option<&Children>,
        Option<&mut Visibility>,
    )>,
    mut parts: Query<(
        &CarPartMaterials,
        &mut MeshTag,
        &mut MeshMaterial3d<CarMaterial>,
    )>,
) {
    let place = |p: &CarPose| placed(ground.as_deref(), p);
    let picked = player.as_deref().copied().unwrap_or_default();
    let repainted = player.is_some_and(|p| p.is_changed());
    let paint = |id: u64| {
        if id == PLAYER_ID {
            picked.colour()
        } else {
            paint_for(id)
        }
    };
    let play = active.0 == Scenario::Play;
    let want: HashMap<u64, &CarPose> = if play {
        view.cars.iter().map(|c| (c.id, c)).collect()
    } else {
        HashMap::new()
    };
    if want.is_empty() && cars.is_empty() {
        return;
    }
    let kit = match &*kit {
        CarKit::Ready(k) => Some(k),
        _ => None,
    };
    let mut have = HashSet::with_capacity(want.len());
    for (e, car, mut t, placeholder, opacity, children, visibility) in &mut cars {
        let upgrade = placeholder
            && want
                .get(&car.0)
                .is_some_and(|p| kit.is_some_and(|k| k.contains_key(&p.kind)));
        match want.get(&car.0) {
            Some(p) if !upgrade && have.insert(car.0) => {
                *t = place(p);
                if placeholder && let Some(mut v) = visibility {
                    v.set_if_neq(placeholder_visibility(p.opacity));
                }
                if let (Some(mut o), Some(children)) = (opacity, children)
                    && (o.0 != p.opacity || (repainted && car.0 == PLAYER_ID))
                {
                    o.0 = p.opacity;
                    let tag = fade_tag(paint(car.0), p.opacity);
                    for child in children.iter() {
                        if let Ok((mats, mut mesh_tag, mut mat)) = parts.get_mut(child) {
                            *mesh_tag = MeshTag::new(tag);
                            let want = if p.opacity < 1.0 {
                                &mats.fading
                            } else {
                                &mats.opaque
                            };
                            if mat.0 != *want {
                                mat.0 = want.clone();
                            }
                            if p.opacity < SHADOW_OPACITY {
                                commands.entity(child).insert(NotShadowCaster);
                            } else {
                                commands.entity(child).remove::<NotShadowCaster>();
                            }
                        }
                    }
                }
            }
            _ => commands.entity(e).try_despawn(),
        }
    }
    for (id, p) in want {
        if have.contains(&id) {
            continue;
        }
        match kit.and_then(|k| k.get(&p.kind)) {
            Some(kit_parts) => {
                let tag = MeshTag::new(fade_tag(paint(id), p.opacity));
                let fading = p.opacity < 1.0;
                commands
                    .spawn((
                        PlayCar(id),
                        CarOpacity(p.opacity),
                        place(p),
                        Visibility::default(),
                        SceneEntity,
                    ))
                    .with_children(|c| {
                        for part in kit_parts {
                            let material = if fading { &part.fading } else { &part.material };
                            let mut part_entity = c.spawn((
                                Mesh3d(part.mesh.clone()),
                                MeshMaterial3d(material.clone()),
                                CarPartMaterials {
                                    opaque: part.material.clone(),
                                    fading: part.fading.clone(),
                                },
                                tag.clone(),
                                lod_range(part.lod),
                                Lod(part.lod as u8),
                            ));
                            if p.opacity < SHADOW_OPACITY {
                                part_entity.insert(NotShadowCaster);
                            }
                        }
                    });
            }
            None => {
                commands.spawn((
                    PlayCar(id),
                    CarPlaceholder,
                    Mesh3d(assets.mesh.clone()),
                    MeshMaterial3d(assets.material.clone()),
                    place(p),
                    placeholder_visibility(p.opacity),
                    SceneEntity,
                ));
            }
        }
    }
}

/// Every 120 frames while cars exist, logs what the main world will draw for them: cars, types,
/// distinct paint colours and distinct (mesh, material) pairs among the visible car parts, the most
/// instanced draws Bevy can need for them. `census_bins` logs the render world's side.
fn census(
    mut frame: Local<u32>,
    cars: Query<&PlayCar, Without<CarPlaceholder>>,
    parts: Query<(
        &ViewVisibility,
        &Mesh3d,
        &MeshMaterial3d<CarMaterial>,
        &MeshTag,
    )>,
    view: Res<CarsView>,
) {
    *frame += 1;
    if !(*frame).is_multiple_of(120) || cars.is_empty() {
        return;
    }
    let (mut pairs, mut tags, mut visible) = (HashSet::new(), HashSet::new(), 0);
    for (vis, mesh, mat, tag) in &parts {
        if vis.get() {
            visible += 1;
            pairs.insert((mesh.id(), mat.id()));
            tags.insert(tag.value);
        }
    }
    let mut kinds: Vec<_> = view.cars.iter().map(|c| c.kind.piece()).collect();
    kinds.sort();
    kinds.dedup();
    info!(
        "cars census: {} kit cars, types {kinds:?}, {} distinct paint colours, {visible} visible parts, {} distinct (mesh, material) pairs",
        cars.iter().count(),
        tags.len(),
        pairs.len()
    );
    CENSUS_REQUESTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

static CENSUS_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Render-world side of the census: in the camera's opaque phase, the bins holding car meshes and
/// how many car entities each bin draws in its one instanced draw.
fn census_bins(
    cameras: Query<&ExtractedView, With<ExtractedCamera>>,
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
) {
    if !CENSUS_REQUESTED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let labels: HashMap<UntypedAssetId, String> = locked(&CAR_MESHES).iter().cloned().collect();
    for v in &cameras {
        let Some(p) = opaque.get(&v.retained_view_entity) else {
            continue;
        };
        let mut bins: Vec<(String, usize)> = p
            .batchable_meshes
            .iter()
            .filter_map(|((_, key), bin)| {
                Some((labels.get(&key.asset_id)?.clone(), bin.entities().len()))
            })
            .collect();
        bins.sort();
        let instances: usize = bins.iter().map(|b| b.1).sum();
        let unbatched = p
            .unbatchable_meshes
            .iter()
            .filter(|((_, key), _)| labels.contains_key(&key.asset_id))
            .map(|(_, b)| b.entities.len())
            .sum::<usize>();
        info!(
            "cars census (render): opaque phase: {} car bins drawing {instances} car instances, {unbatched} unbatched; multidraw batch sets (all meshes): {}; bins {bins:?}",
            bins.len(),
            p.multidrawable_meshes.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn car_mesh_has_the_placeholder_size_and_sits_on_the_ground() {
        let m = car_mesh();
        let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions missing");
        };
        let (lo, hi) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
            (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
        });
        assert!((hi - lo - CAR_SIZE).abs().max_element() < 1e-4, "{lo} {hi}");
        assert!(lo.y.abs() < 1e-6 && (lo.x + hi.x).abs() < 1e-6 && (lo.z + hi.z).abs() < 1e-6);
        assert!(m.attribute(Mesh::ATTRIBUTE_COLOR).is_some());
    }

    #[test]
    fn transform_faces_the_heading() {
        for (yaw, dir) in [
            (0.0, Vec3::X),
            (std::f32::consts::FRAC_PI_2, Vec3::Z),
            (std::f32::consts::PI, -Vec3::X),
        ] {
            let t = car_transform(&CarPose {
                id: 0,
                kind: CarKind::Sedan,
                pos: [3.0, -2.0],
                yaw,
                opacity: 1.0,
                lamps: 0.0,
            });
            assert!((t.rotation * Vec3::X - dir).length() < 1e-5, "yaw {yaw}");
            assert_eq!(t.translation, Vec3::new(3.0, ROAD_SURFACE_Y, -2.0));
        }
    }

    /// Seeds spread over every type and most of the palette, deterministically.
    #[test]
    fn the_players_paints_have_names_and_come_round() {
        let blue = PlayerPaint::default();
        assert_eq!(blue.name(), "blue");
        let mut p = blue;
        let mut seen = HashSet::new();
        for _ in 0..PALETTE.len() {
            assert_eq!(PlayerPaint::named(p.name()), Some(p));
            assert_eq!(p.colour(), PALETTE[p.0]);
            seen.insert(p.name());
            p = p.next();
        }
        assert_eq!((p, seen.len()), (blue, PALETTE.len()));
        assert_eq!(PlayerPaint::named("tartan"), None);
    }

    #[test]
    fn seeds_pick_every_type_and_many_colours() {
        let mut kinds = HashMap::new();
        let mut colours = HashSet::new();
        for id in 0..200u64 {
            *kinds.entry(CarKind::from_seed(id)).or_insert(0) += 1;
            colours.insert(paint_for(id));
            assert_eq!(CarKind::from_seed(id), CarKind::from_seed(id));
            assert_eq!(paint_for(id), paint_for(id));
        }
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        assert!(kinds[&CarKind::Sedan] > kinds[&CarKind::Van], "{kinds:?}");
        assert_eq!(colours.len(), PALETTE.len());
        // The first ten cars of a run already show at least six colours.
        let first: HashSet<_> = (0..10u64).map(paint_for).collect();
        assert!(first.len() >= 6, "{first:?}");
    }

    /// The builtin catalog, which carries the level crossing tile (`data/tiles/rail_road_crossing.ron`).
    fn catalog_with_crossing() -> hex_core::TileCatalog {
        hex_core::TileCatalog::builtin().unwrap()
    }

    /// The crossing deck's top, flush with the rail heads: `RAIL_TOP` in `_rail.py`.
    const DECK_TOP: f32 = 0.46;
    /// Widest lane offset a car drives at (`hex_sim::MAX_LANE_OFFSET`).
    const LANE_OFFSET: f32 = 1.5;

    fn road_lines(def: &hex_core::TileDef) -> Vec<Vec<Vec2>> {
        def.networks
            .iter()
            .zip(crate::play::scatter::lanes(def))
            .filter(|(n, _)| n.kind == hex_core::NetworkKind::Road)
            .map(|(_, (line, _))| line)
            .collect()
    }

    fn pose(kind: CarKind, pos: Vec2, dir: Vec2) -> CarPose {
        CarPose {
            id: 0,
            kind,
            pos: pos.into(),
            yaw: dir.y.atan2(dir.x),
            opacity: 1.0,
            lamps: 0.0,
        }
    }

    /// The crossing's road, edge 1 to edge 4 through the tile centre, both ways.
    fn crossing_runs(c: &hex_core::TileCatalog) -> [(Vec2, Vec2); 2] {
        let line = road_lines(c.get("rail_road_crossing").unwrap()).remove(0);
        let (a, b) = (line[0], *line.last().unwrap());
        [(a, b), (b, a)]
    }

    /// Criterion: a car over the level crossing's deck stands at the rail tops, level.
    #[test]
    fn a_car_on_the_crossing_deck_rides_at_the_rail_tops() {
        let c = catalog_with_crossing();
        let g = crate::walk::tests::world_in(&c, &[(0, 0, "rail_road_crossing", 0)]);
        let mut ys = vec![];
        for (from, to) in crossing_runs(&c) {
            let d = (to - from).normalize();
            for off in [-LANE_OFFSET, LANE_OFFSET] {
                // Where the lane crosses the track's axis (tile z = 0), the middle of the deck.
                let r = Vec2::new(-d.y, d.x) * off;
                let at = r - d * (r.y / d.y);
                for kind in CarKind::ALL {
                    let t = grounded_transform(&pose(kind, at, d), |q| g.ride(q, ROAD_SURFACE_Y));
                    assert!(
                        (t.translation.y - DECK_TOP).abs() < 0.01,
                        "{kind:?} at {at} offset {off}: y {}",
                        t.translation.y
                    );
                    assert!((t.rotation * Vec3::X).y.abs() < 0.01, "{kind:?} pitched");
                    ys.push(t.translation.y);
                }
            }
        }
        println!("cars over the crossing deck stand at {ys:.4?}");
    }

    /// Driving over the crossing, both axles stay on the road surface up the ramp, across the deck
    /// (its flangeways bridged) and down; the body pitches to the grade and clears the crest.
    #[test]
    fn cars_ride_the_crossing_ramps_on_both_axles() {
        let c = catalog_with_crossing();
        let g = crate::walk::tests::world_in(&c, &[(0, 0, "rail_road_crossing", 0)]);
        let ride = |q: Vec2| g.ride(q, ROAD_SURFACE_Y);
        let (mut steepest, mut sag) = (0.0f32, f32::MIN);
        for (from, to) in crossing_runs(&c) {
            let d = (to - from).normalize();
            for off in [-LANE_OFFSET, LANE_OFFSET] {
                let r = Vec2::new(-d.y, d.x) * off;
                for kind in CarKind::ALL {
                    let (front, rear) = kind.axles();
                    let (mut top, mut last) = (f32::MIN, None::<f32>);
                    let n = (from.distance(to) / 0.05) as usize;
                    for i in 0..=n {
                        let at = from.lerp(to, i as f32 / n as f32) + r;
                        let t = grounded_transform(&pose(kind, at, d), ride);
                        let y = t.translation.y;
                        assert!(y >= ROAD_SURFACE_Y - 1e-6, "{kind:?} at {at}: y {y}");
                        if let Some(prev) = last {
                            assert!(
                                (y - prev).abs() < 0.02,
                                "{kind:?} jumps at {at}: {prev}->{y}"
                            );
                        }
                        last = Some(y);
                        top = top.max(y);
                        for axle in [front, rear] {
                            let contact = t.transform_point(Vec3::new(axle, 0.0, 0.0));
                            let tyre = d * TYRE_HALF_SPAN;
                            let under = ride(contact.xz() - tyre).max(ride(contact.xz() + tyre));
                            assert!(
                                (contact.y - under).abs() < 0.01,
                                "{kind:?} at {at}: axle {axle} at {} over ground {under}",
                                contact.y
                            );
                        }
                        steepest = steepest.max((t.rotation * Vec3::X).y.abs());
                        // The ground under the body, front bumper to back, measured up from the
                        // line the axles stand on: the sedan's sill is 0.30 m above it.
                        for k in -21..=21 {
                            let x = k as f32 * 0.1;
                            let line = t.transform_point(Vec3::new(x, 0.0, 0.0));
                            sag = sag.max(ride(line.xz()) - line.y);
                        }
                    }
                    assert!((top - DECK_TOP).abs() < 0.01, "{kind:?} tops out at {top}");
                }
            }
        }
        println!(
            "crossing: steepest pitch sin {steepest:.3}, ground above the wheel line {sag:.3} m"
        );
        assert!((0.05..0.25).contains(&steepest), "pitch {steepest}");
        assert!(
            sag < 0.2,
            "the body would scrape: ground {sag} m above the wheel line"
        );
    }

    /// Criterion: on every tile of the catalog (straight, bends, junction, the river road bridge,
    /// house and shop driveways) a car stays at the road crown, and those tiles never search their
    /// surface for it.
    #[test]
    fn cars_on_every_road_tile_stay_on_the_crown() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut checked = vec![];
        // The level crossing's raised deck is the deck tests' (`a_car_on_the_crossing_deck_...`).
        // A sloped road (the P4 ramp) climbs its field: `car_pitches_on_a_ramp` rides it.
        for def in c
            .tiles()
            .iter()
            .filter(|d| d.id != "rail_road_crossing" && !d.is_sloped())
        {
            let lines = road_lines(def);
            if lines.is_empty() && def.parking.is_empty() {
                continue;
            }
            let s = crate::walk::tests::surface(def).unwrap();
            let top = crate::walk::ride_max(def, &s);
            assert!(
                top <= ROAD_SURFACE_Y + crate::walk::RIDE_FLAT,
                "{}: car paths reach {top}",
                def.id
            );
            checked.push(format!("{} {top:.3}", def.id));
            let mut pts = vec![];
            for line in &lines {
                for w in line.windows(2) {
                    let d = (w[1] - w[0]).normalize();
                    let n = (w[0].distance(w[1]) / 0.25) as usize;
                    for i in 0..=n {
                        for k in -8..=8 {
                            let side = Vec2::new(-d.y, d.x) * (k as f32 * 0.2);
                            pts.push((w[0].lerp(w[1], i as f32 / n as f32) + side, d));
                        }
                    }
                }
            }
            for spot in &def.parking {
                for p in [spot.pose()]
                    .iter()
                    .chain(&spot.enter)
                    .chain(&spot.back)
                    .chain(&spot.back_alt)
                    .chain(&spot.leave)
                {
                    let a = p.yaw_deg.to_radians();
                    pts.push((Vec2::from(p.at), Vec2::new(a.cos(), a.sin())));
                }
            }
            for rotation in [0u8, 1, 4] {
                let g = crate::walk::tests::world_in(&c, &[(0, 0, def.id.as_str(), rotation)]);
                for &(p, d) in &pts {
                    let [x, _, z] = crate::play::scatter::turn(rotation, [p.x, 0.0, p.y]);
                    let [dx, _, dz] = crate::play::scatter::turn(rotation, [d.x, 0.0, d.y]);
                    let (p, d) = (Vec2::new(x, z), Vec2::new(dx, dz));
                    assert_eq!(
                        g.ride(p, ROAD_SURFACE_Y),
                        ROAD_SURFACE_Y,
                        "{} at {p}",
                        def.id
                    );
                    for kind in CarKind::ALL {
                        let car = pose(kind, p, d);
                        let t = grounded_transform(&car, |q| g.ride(q, ROAD_SURFACE_Y));
                        assert_eq!(t, car_transform(&car), "{} {kind:?} at {p}", def.id);
                    }
                }
            }
        }
        println!("flat car paths (highest ground): {checked:?}");
        for id in [
            "road_straight",
            "road_junction",
            "river_road_bridge",
            "house_cluster",
        ] {
            assert!(
                checked.iter().any(|s| s.starts_with(id)),
                "{id} not checked"
            );
        }
    }

    /// Elevation (P4): a car on the road ramp (level 0, edge 3 to edge 0, a level-1 road beyond)
    /// pitches up the ramp's middle grade, `4 / (2a - 4)` for the apothem `a` (the vertical
    /// curves, Task 4), and sits level where the ramp meets the flat roads at both ends, where
    /// the wheels ride each road's own level.
    #[test]
    fn car_pitches_on_a_ramp() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let g = crate::walk::tests::world_at(
            &c,
            &[
                (-1, 0, "road_straight", 0, 0),
                (0, 0, "road_ramp", 0, 0),
                (1, 0, "road_straight", 0, 1),
            ],
        );
        let a = hex_core::HEX_RADIUS * 3f32.sqrt() / 2.0;
        let grade = (4.0 / (2.0 * a - 4.0)).atan();
        let pitch = |t: &Transform| (t.rotation * Vec3::X).y.asin();
        for kind in CarKind::ALL {
            let mid = placed(Some(&g), &pose(kind, Vec2::ZERO, Vec2::X));
            assert!(
                (pitch(&mid) - grade).abs() < 0.02,
                "{kind:?} mid-slope pitch {} vs {grade}",
                pitch(&mid)
            );
            assert!(
                (mid.translation.y - (2.0 + ROAD_SURFACE_Y)).abs() < 0.1,
                "{kind:?} mid-slope at {}",
                mid.translation
            );
            // Centred on an edge, one axle stands in the 4 m vertical curve: the van's front tyre
            // 1.9 m into it lifts 0.08 m over its 3 m wheelbase (0.023 rad), level otherwise.
            for (x, level) in [(-a, 0.0), (a, 1.0)] {
                let t = placed(Some(&g), &pose(kind, Vec2::new(x, 0.0), Vec2::X));
                assert!(
                    pitch(&t).abs() < 0.03,
                    "{kind:?} at x {x}: pitch {}",
                    pitch(&t)
                );
                assert!(
                    (t.translation.y - (level * hex_core::LEVEL_STEP + ROAD_SURFACE_Y)).abs()
                        < 0.05,
                    "{kind:?} at x {x}: {}",
                    t.translation
                );
            }
        }
    }

    /// Elevation (P4, raised village tiles 2026-11-13): on a level-1 bakery or house cluster, a
    /// car on the through road, at each parking spot and along every parking path stands level on
    /// the raised road crown, one `LEVEL_STEP` above where it stands on the ground.
    #[test]
    fn a_car_parks_on_a_raised_bakery_and_house_cluster() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let top = hex_core::LEVEL_STEP + ROAD_SURFACE_Y;
        for id in ["bakery", "house_cluster"] {
            let def = c.get(id).unwrap();
            let mut pts: Vec<(Vec2, Vec2)> = vec![];
            for line in road_lines(def) {
                for w in line.windows(2) {
                    pts.push((w[0].lerp(w[1], 0.5), (w[1] - w[0]).normalize()));
                }
            }
            for spot in &def.parking {
                for p in [spot.pose()]
                    .iter()
                    .chain(&spot.enter)
                    .chain(&spot.back)
                    .chain(&spot.back_alt)
                    .chain(&spot.leave)
                {
                    let a = p.yaw_deg.to_radians();
                    pts.push((Vec2::from(p.at), Vec2::new(a.cos(), a.sin())));
                }
            }
            assert!(def.parking.len() >= 2, "{id}");
            for rotation in [0u8, 3] {
                let g = crate::walk::tests::world_at(&c, &[(0, 0, id, rotation, 1)]);
                for &(p, d) in &pts {
                    let [x, _, z] = crate::play::scatter::turn(rotation, [p.x, 0.0, p.y]);
                    let [dx, _, dz] = crate::play::scatter::turn(rotation, [d.x, 0.0, d.y]);
                    let (p, d) = (Vec2::new(x, z), Vec2::new(dx, dz));
                    for kind in CarKind::ALL {
                        let t = placed(Some(&g), &pose(kind, p, d));
                        assert!(
                            (t.translation.y - top).abs() < 1e-3
                                && (t.rotation * Vec3::X).y.abs() < 1e-3,
                            "{id} r{rotation} {kind:?} at {p}: {t:?}"
                        );
                    }
                }
            }
        }
    }

    /// Rivers at levels (P4, spec "Cars and trains on bridges at levels"): a car crossing a raised
    /// road bridge rides its deck at the bridge's level, `level * LEVEL_STEP` above where it rides
    /// the same bridge at level 0, with the same attitude, at every road segment and rotation.
    #[test]
    fn a_car_crosses_a_raised_road_bridge_at_its_level() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let def = c.get("river_road_bridge").unwrap();
        let mut pts: Vec<(Vec2, Vec2)> = vec![];
        for line in road_lines(def) {
            for w in line.windows(2) {
                pts.push((w[0].lerp(w[1], 0.5), (w[1] - w[0]).normalize()));
            }
        }
        assert!(!pts.is_empty());
        for rotation in [0u8, 1, 3] {
            let at = |level: u8| {
                crate::walk::tests::world_at(&c, &[(0, 0, "river_road_bridge", rotation, level)])
            };
            let ground = at(0);
            for level in [1u8, 2] {
                let raised = at(level);
                let lift = f32::from(level) * hex_core::LEVEL_STEP;
                for &(p, d) in &pts {
                    let [x, _, z] = crate::play::scatter::turn(rotation, [p.x, 0.0, p.y]);
                    let [dx, _, dz] = crate::play::scatter::turn(rotation, [d.x, 0.0, d.y]);
                    let (p, d) = (Vec2::new(x, z), Vec2::new(dx, dz));
                    for kind in CarKind::ALL {
                        let low = placed(Some(&ground), &pose(kind, p, d));
                        let high = placed(Some(&raised), &pose(kind, p, d));
                        assert!(
                            (high.translation.y - low.translation.y - lift).abs() < 1e-3
                                && high.rotation.angle_between(low.rotation) < 1e-3,
                            "r{rotation} level {level} {kind:?} at {p}: {low:?} vs {high:?}"
                        );
                    }
                }
            }
        }
    }

    /// Elevation (P4): a car nearing a tunnel's arch stays level on the portal's road while it
    /// fades. Its front wheels reach past edge 0 into the cover meadow one level up, which has no
    /// road: they ride the car's own level there, not the cover's top. So do wheels past a raised
    /// road's open end.
    #[test]
    fn a_car_entering_a_tunnel_stays_on_the_portal_road() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let g = crate::walk::tests::world_at(
            &c,
            &[(0, 0, "road_tunnel_portal", 0, 0), (1, 0, "meadow", 0, 1)],
        );
        let a = hex_core::HEX_RADIUS * 3f32.sqrt() / 2.0;
        for kind in CarKind::ALL {
            for x in [a - 3.0, a - 1.5, a - 0.5] {
                let p = pose(kind, Vec2::new(x, -LANE_OFFSET), Vec2::X);
                let t = placed(Some(&g), &p);
                assert!(
                    (t.translation.y - ROAD_SURFACE_Y).abs() < 1e-3
                        && (t.rotation * Vec3::X).y.abs() < 1e-3,
                    "{kind:?} at x {x}: {t:?}"
                );
            }
        }
        // A raised road's open end: the wheels past the map edge ride the road's level.
        let end = crate::walk::tests::world_at(&c, &[(0, 0, "road_straight", 0, 1)]);
        let top = hex_core::LEVEL_STEP + ROAD_SURFACE_Y;
        for kind in CarKind::ALL {
            let t = placed(Some(&end), &pose(kind, Vec2::new(a - 0.5, 0.0), Vec2::X));
            assert!(
                (t.translation.y - top).abs() < 1e-3 && (t.rotation * Vec3::X).y.abs() < 1e-3,
                "{kind:?} at the raised end: {t:?}"
            );
        }
    }

    /// The placeholder body drawn before the car kit loads cannot fade, so it hides while its
    /// pose is fully transparent (a car inside a tunnel) and shows again once the car comes out.
    #[test]
    fn a_placeholder_car_hides_at_zero_opacity() {
        let mut app = App::new();
        app.insert_resource(ActiveScenario(Scenario::Play))
            .insert_resource(CarAssets {
                mesh: Handle::default(),
                material: Handle::default(),
            })
            .init_resource::<CarKit>()
            .insert_resource(CarsView {
                cars: vec![CarPose {
                    id: 4,
                    kind: CarKind::Sedan,
                    pos: [0.0, 0.0],
                    yaw: 0.0,
                    opacity: 0.0,
                    lamps: 0.0,
                }],
            })
            .add_systems(Update, sync);
        let vis = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<&Visibility, With<CarPlaceholder>>();
            q.iter(app.world()).copied().collect::<Vec<_>>()
        };
        app.update();
        assert_eq!(vis(&mut app), vec![Visibility::Hidden], "in the tunnel");
        app.world_mut().resource_mut::<CarsView>().cars[0].opacity = 1.0;
        app.update();
        assert_eq!(
            vis(&mut app),
            vec![Visibility::Inherited],
            "out of the tunnel"
        );
        app.world_mut().resource_mut::<CarsView>().cars[0].opacity = 0.0;
        app.update();
        assert_eq!(vis(&mut app), vec![Visibility::Hidden], "back in");
    }

    #[test]
    fn paint_tag_packs_srgb_bytes_for_unpack4x8unorm() {
        assert_eq!(paint_tag([0x11, 0x22, 0x33]), 0x0033_2211);
        // A fading car's transparency rides in the top byte: none when opaque, all when gone.
        assert_eq!(fade_tag([0x11, 0x22, 0x33], 1.0), 0x0033_2211);
        assert_eq!(fade_tag([0x11, 0x22, 0x33], 0.0), 0xFF33_2211);
        assert_eq!(fade_tag([0x11, 0x22, 0x33], 0.5) >> 24, 128);
        let manifest = parse_manifest(MANIFEST).unwrap();
        for k in CarKind::ALL {
            assert!(
                manifest.pieces.iter().any(|p| p.id == k.piece()),
                "{} missing from the kit manifest",
                k.piece()
            );
        }
    }
}
