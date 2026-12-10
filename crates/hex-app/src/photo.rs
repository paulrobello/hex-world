//! Photo mode (PRD §4.6): a free camera detached from the orbit rig, depth of field with a
//! tilt-shift preset, exposure, FOV and roll, an agent pause, and PNG export at 1×, 2× or 4×
//! through an offscreen render target.
//!
//! Enter and exit follow `GameState::photo_mode`, so the P key, Esc, the `toggle` command and the
//! overlay share one snapshot and one restore. A click on the scene (the overlay's `focus_at`) focuses
//! Tilt and Manual on the surface under it: [`focus_pick`] marches the view ray over the walk ground
//! (`hex_play::walk::WalkGround`, the kit ground and water tops) and tests the drawn props
//! (houses, trees with their crowns, rocks) on the CPU, and takes the nearest. Photo mode changes the projection, the exposure, the
//! tilt-shift override and, for Manual DOF only, Bevy's `DepthOfField` post pass. It adds no
//! prepass, so no kit or water pipeline gains a binding: kit forward sits at exactly WebGPU's 16
//! sampled textures beside refracting water (ADR 0002).
use std::collections::VecDeque;

use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, RenderTarget};
use bevy::post_process::dof::DepthOfField;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::window::PrimaryWindow;
use hex_play::walk::{WalkGround, prop_kind};
use hex_render::{AgentsPaused, GpuLimits, tilt_shift::TiltOverride};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::camera::{focus, free_rotation, yaw_pitch};
use crate::capture;
use crate::game::{GameEvent, GameState, publish_event};

/// The depth-of-field choice in the photo panel (mockup S8.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dof {
    Off,
    /// The game camera's tilt-shift kernel, focused by the panel (one pass, PRD §9.1).
    #[default]
    Tilt,
    /// Bevy's lens depth of field, focused by the panel.
    Manual,
}

pub const FOCUS_M: (f32, f32) = (1.0, 1000.0);
pub const APERTURE_F: (f32, f32) = (1.4, 22.0);
pub const EXPOSURE_EV: (f32, f32) = (-3.0, 3.0);
pub const FOV_DEG: (f32, f32) = (15.0, 100.0);
pub const ROLL_DEG: (f32, f32) = (-45.0, 45.0);
pub const EXPORT_SCALES: [u32; 3] = [1, 2, 4];
/// The largest export scale offered: 4× natively, 2× on the web until a 4× export there is tested
/// for GPU memory (owner, 2026-10-14).
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_EXPORT_SCALE: u32 = 4;
#[cfg(target_arch = "wasm32")]
pub const MAX_EXPORT_SCALE: u32 = 2;
/// The diorama reads as a miniature, so the manual lens uses a sensor this many times Bevy's
/// 18.66 mm default (blur in pixels grows linearly with it). At true scale f/2.8 focused at 20 m
/// blurs a 60 m background by about 0.3 px at 800 px tall; here by about 17 px.
pub const MINIATURE_SENSOR: f32 = 60.0;
/// Frames the offscreen target renders before its capture, so TAA settles at the new size.
pub const EXPORT_WARM_FRAMES: u32 = 8;

/// Panel values; they persist between photo sessions except where `enter` resets them.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PhotoSettings {
    pub dof: Dof,
    /// View-space depth of the focus (m).
    pub focus_m: f32,
    /// The tilt-shift band's screen row, 0 at the top: 0.5 (the optical axis) until a click
    /// focuses on another row.
    pub focus_row: f32,
    /// f-number.
    pub aperture: f32,
    /// Stops added to the camera's exposure (positive is brighter).
    pub exposure_ev: f32,
    pub fov_deg: f32,
    pub roll_deg: f32,
    pub pause_agents: bool,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        Self {
            dof: Dof::Tilt,
            focus_m: 64.0,
            focus_row: 0.5,
            aperture: 2.8,
            exposure_ev: 0.0,
            fov_deg: 45.0,
            roll_deg: 0.0,
            pause_agents: true,
        }
    }
}

/// The `photo` command: any subset of the panel, each value clamped to its slider range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct PhotoPatch {
    pub dof: Option<Dof>,
    pub focus: Option<f32>,
    pub aperture: Option<f32>,
    pub exposure: Option<f32>,
    pub fov: Option<f32>,
    pub roll: Option<f32>,
    pub pause_agents: Option<bool>,
}

fn clamp_finite(v: Option<f32>, (lo, hi): (f32, f32), slot: &mut f32) {
    if let Some(v) = v.filter(|v| v.is_finite()) {
        *slot = v.clamp(lo, hi);
    }
}

impl PhotoSettings {
    pub fn apply(&mut self, p: &PhotoPatch) {
        if let Some(d) = p.dof {
            self.dof = d;
        }
        clamp_finite(p.focus, FOCUS_M, &mut self.focus_m);
        // The Focus distance slider takes the focus back from a click (owner 2026-10-14): the band
        // returns to the screen centre. A `focus_at` in the same command resolves after this.
        if p.focus.is_some() {
            self.focus_row = 0.5;
        }
        clamp_finite(p.aperture, APERTURE_F, &mut self.aperture);
        clamp_finite(p.exposure, EXPOSURE_EV, &mut self.exposure_ev);
        clamp_finite(p.fov, FOV_DEG, &mut self.fov_deg);
        clamp_finite(p.roll, ROLL_DEG, &mut self.roll_deg);
        if let Some(b) = p.pause_agents {
            self.pause_agents = b;
        }
    }
}

/// The lens fields photo mode changes on Bevy's `DepthOfField`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub focal_distance: f32,
    pub aperture_f_stops: f32,
    pub sensor_height: f32,
    pub max_coc_px: f32,
}

impl Lens {
    fn of(d: &DepthOfField) -> Self {
        Self {
            focal_distance: d.focal_distance,
            aperture_f_stops: d.aperture_f_stops,
            sensor_height: d.sensor_height,
            max_coc_px: d.max_circle_of_confusion_diameter,
        }
    }

    fn write(&self, d: &mut DepthOfField) {
        d.focal_distance = self.focal_distance;
        d.aperture_f_stops = self.aperture_f_stops;
        d.sensor_height = self.sensor_height;
        d.max_circle_of_confusion_diameter = self.max_coc_px;
    }
}

/// What photo mode changes on the game camera (the orbit camera, or the walker's eye when photo
/// mode is opened from walk mode), taken on enter and written back on exit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraSnapshot {
    pub transform: Transform,
    /// Vertical FOV in radians.
    pub fov: f32,
    pub ev100: Option<f32>,
    pub lens: Option<Lens>,
    /// The time-of-day exposure offset in `ev100` on entry, so the exposure keeps following the
    /// clock while photo mode holds it and the camera gets the current one back on exit.
    pub tod_ev100: f32,
}

impl CameraSnapshot {
    /// The snapshot with its `ev100` moved from the entry hour's exposure offset to `tod_ev100`.
    fn at_tod(self, tod_ev100: f32) -> CameraSnapshot {
        CameraSnapshot {
            ev100: self.ev100.map(|e| e - self.tod_ev100 + tod_ev100),
            tod_ev100,
            ..self
        }
    }
}

/// The camera state photo mode wants this frame. `lens: None` means the camera carries no
/// `DepthOfField` (the play camera drops the gate's far-focus one), so Manual inserts it and every
/// other choice and the exit take it off again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoLook {
    pub rotation: Quat,
    pub fov: f32,
    pub ev100: Option<f32>,
    pub lens: Option<Lens>,
    pub tilt: Option<TiltOverride>,
}

/// Tilt-shift strength for an f-number: full at f/1.4, gone at f/22, logarithmic between.
pub fn aperture_strength(f: f32) -> f32 {
    let (lo, hi) = APERTURE_F;
    ((hi / f.clamp(lo, hi)).log2() / (hi / lo).log2()).clamp(0.0, 1.0)
}

/// Panel values on entering: focus on the camera's focus point and keep its framing, so
/// entering never jumps the view. DOF mode, aperture and the pause persist.
pub fn on_enter(s: &mut PhotoSettings, snap: &CameraSnapshot) {
    let t = &snap.transform;
    s.focus_m = t.translation.distance(focus(t)).clamp(FOCUS_M.0, FOCUS_M.1);
    s.focus_row = 0.5;
    s.fov_deg = snap.fov.to_degrees().clamp(FOV_DEG.0, FOV_DEG.1);
    s.roll_deg = 0.0;
    s.exposure_ev = 0.0;
}

/// The look for the panel, given the snapshot and the view direction the free camera has now.
/// `export_scale` widens the lens's pixel blur cap so a 4× export blurs as much as the screen.
pub fn look(
    s: &PhotoSettings,
    snap: &CameraSnapshot,
    forward: Vec3,
    export_scale: u32,
) -> PhotoLook {
    let (yaw, pitch) = yaw_pitch(forward);
    let lens = match s.dof {
        Dof::Manual => {
            let base = snap
                .lens
                .unwrap_or_else(|| Lens::of(&DepthOfField::default()));
            Some(Lens {
                focal_distance: s.focus_m,
                aperture_f_stops: s.aperture,
                sensor_height: base.sensor_height * MINIATURE_SENSOR,
                max_coc_px: base.max_coc_px * export_scale as f32,
            })
        }
        Dof::Off | Dof::Tilt => snap.lens,
    };
    PhotoLook {
        rotation: free_rotation(yaw, pitch, s.roll_deg.to_radians()),
        fov: s.fov_deg.to_radians(),
        // ev100 counts down as the image brightens.
        ev100: snap.ev100.map(|e| e - s.exposure_ev),
        lens,
        tilt: (s.dof == Dof::Tilt).then(|| TiltOverride {
            focus_m: s.focus_m,
            focus_uv_y: s.focus_row,
            strength: aperture_strength(s.aperture),
        }),
    }
}

/// The open photo session: `Some` while the game is in photo mode.
#[derive(Resource, Default)]
pub struct PhotoSession {
    pub saved: Option<CameraSnapshot>,
}

type PhotoCamera<'a> = (
    &'a mut Transform,
    &'a mut Projection,
    Option<&'a mut Exposure>,
    Option<&'a mut DepthOfField>,
);

/// Enters and leaves photo mode on `GameState::photo_mode` edges and applies the panel while it is
/// on (after `game::apply_actions`, which moves the free camera).
#[allow(clippy::too_many_arguments)]
pub fn sync(
    mut commands: Commands,
    game: Res<GameState>,
    mut session: ResMut<PhotoSession>,
    mut settings: ResMut<PhotoSettings>,
    exports: Res<PhotoExports>,
    tilt: Option<Res<TiltOverride>>,
    mut paused: ResMut<AgentsPaused>,
    clock: (
        Option<Res<hex_render::hooks::TimeOfDay>>,
        Option<Res<hex_render::ActiveScenario>>,
    ),
    mut cams: Query<(Entity, PhotoCamera), hex_render::post::GameCamera>,
) {
    let Some((cam, (mut t, mut proj, mut exposure, mut dof))) = cams.iter_mut().next() else {
        return;
    };
    let tod_ev100 = match clock {
        (Some(tod), Some(s)) => hex_render::hooks::tod_ev100_offset(s.0, &tod),
        _ => 0.0,
    };
    let fov = match &*proj {
        Projection::Perspective(p) => p.fov,
        _ => return,
    };
    match (game.photo_mode, session.saved) {
        (true, None) => {
            let snap = CameraSnapshot {
                transform: *t,
                fov,
                ev100: exposure.as_ref().map(|e| e.ev100),
                lens: dof.as_deref().map(Lens::of),
                tod_ev100,
            };
            on_enter(&mut settings, &snap);
            session.saved = Some(snap);
            info!("photo mode: on");
        }
        (false, Some(snap)) => {
            let snap = snap.at_tod(tod_ev100);
            *t = snap.transform;
            if let Projection::Perspective(p) = &mut *proj {
                p.fov = snap.fov;
            }
            if let (Some(e), Some(v)) = (exposure.as_deref_mut(), snap.ev100) {
                e.ev100 = v;
            }
            set_lens(&mut commands, cam, dof.as_deref_mut(), snap.lens);
            commands.remove_resource::<TiltOverride>();
            paused.0 = false;
            session.saved = None;
            info!("photo mode: off, camera restored");
            return;
        }
        (false, None) => return,
        (true, Some(_)) => {}
    }
    let snap = session.saved.expect("set above").at_tod(tod_ev100);
    session.saved = Some(snap);
    let l = look(&settings, &snap, *t.forward(), exports.scale());
    if t.rotation != l.rotation {
        t.rotation = l.rotation;
    }
    if let Projection::Perspective(p) = &mut *proj
        && p.fov != l.fov
    {
        p.fov = l.fov;
    }
    if let (Some(e), Some(v)) = (exposure.as_deref_mut(), l.ev100)
        && e.ev100 != v
    {
        e.ev100 = v;
    }
    set_lens(&mut commands, cam, dof.as_deref_mut(), l.lens);
    match (l.tilt, tilt.as_deref()) {
        (Some(want), Some(have)) if want == *have => {}
        (Some(want), _) => commands.insert_resource(want),
        (None, Some(_)) => commands.remove_resource::<TiltOverride>(),
        (None, None) => {}
    }
    paused.0 = settings.pause_agents;
}

/// The world ray through normalised screen point `uv` (0..1, origin top left) of a perspective
/// camera at `t` with vertical `fov` (radians) and `aspect` (width over height). Built from the
/// transform, since `Camera::viewport_to_world` reads matrices a frame behind `sync`.
pub fn view_ray(t: &Transform, fov: f32, aspect: f32, uv: Vec2) -> Ray3d {
    let k = (fov * 0.5).tan();
    let dir = Vec3::new(
        (2.0 * uv.x - 1.0) * k * aspect,
        (1.0 - 2.0 * uv.y) * k,
        -1.0,
    );
    Ray3d::new(
        t.translation,
        Dir3::new(t.rotation * dir).unwrap_or(t.forward()),
    )
}

/// Where `ray` first comes down onto the surface `top` (a height at world XZ, `None` where nothing
/// is drawn) within `max` metres, or `None`. Steps grow with distance (1 %, at least 10 cm) and the
/// crossing is refined by bisection; a ray that starts under the surface counts only once it is out.
pub fn march(ray: Ray3d, max: f32, top: impl Fn(Vec2) -> Option<f32>) -> Option<Vec3> {
    let under = |t: f32| {
        let p = ray.get_point(t);
        top(p.xz()).is_some_and(|h| p.y <= h)
    };
    let mut prev = 0.05;
    let mut above = !under(prev);
    while prev < max {
        let t = (prev + (prev * 0.01).max(0.1)).min(max);
        if under(t) {
            if above {
                let (mut lo, mut hi) = (prev, t);
                for _ in 0..24 {
                    let mid = 0.5 * (lo + hi);
                    if under(mid) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(ray.get_point(hi));
            }
        } else {
            above = true;
        }
        prev = t;
    }
    None
}

/// The first surface under normalised screen point `uv` for a camera at `t`, out to the far end of
/// the focus range, and what it is: the walk ground's visible top (`ground` or `water`) or the
/// nearer drawn prop (its `walk::prop_kind`, `WalkGround::pick_prop`). Where no ground is
/// built (another scenario, or the kit still loading) it is the plane y = 0.
pub fn pick_point(
    t: &Transform,
    fov: f32,
    aspect: f32,
    uv: Vec2,
    ground: Option<&WalkGround>,
) -> Option<(Vec3, &'static str)> {
    let ray = view_ray(t, fov, aspect, uv);
    // Out to where the view depth reaches the far end of the focus range.
    let max = FOCUS_M.1 / ray.direction.dot(*t.forward()).max(0.05);
    let Some(g) = ground.filter(|g| !g.is_empty()) else {
        return march(ray, max, |_| Some(0.0)).map(|p| (p, "ground"));
    };
    let land = march(ray, max, |p| g.top(p)).map(|p| {
        let kind = if g.water_depth(p.xz()) > 0.0 {
            "water"
        } else {
            "ground"
        };
        (p.distance(ray.origin), p, kind)
    });
    let prop = g
        .pick_prop(ray, max)
        .map(|(d, piece)| (d, ray.get_point(d), prop_kind(piece).as_str()));
    land.into_iter()
        .chain(prop)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p, kind)| (p, kind))
}

/// View-space depth of world point `p` from a camera at `t`: what the tilt-shift band and the lens
/// focus on (both read view z, not distance along the ray).
pub fn view_depth(t: &Transform, p: Vec3) -> f32 {
    (p - t.translation).dot(*t.forward())
}

/// Click-to-focus: the pending request from the `photo` command's `focus_at` and what the last
/// one found, for the state JSON.
#[derive(Resource, Default, Debug)]
pub struct PhotoFocus {
    pub request: Option<Vec2>,
    /// Clicks that landed on a surface and refocused.
    pub picks: u64,
    /// Clicks that met nothing (the sky, past the map) and kept the focus.
    pub misses: u64,
    /// The surface point the last landed click focused on.
    pub point: Option<Vec3>,
    /// What that point is on: `ground`, `water` or a `walk::prop_kind`.
    pub hit: Option<&'static str>,
}

/// Focuses on the surface under a pending click (after `sync`, so the free camera's rotation and
/// FOV are this frame's). Tilt moves the band to the clicked row and both Tilt and Manual take the
/// point's view depth; with DOF off, or outside photo mode, the click does nothing.
pub fn focus_pick(
    session: Res<PhotoSession>,
    mut focus: ResMut<PhotoFocus>,
    mut settings: ResMut<PhotoSettings>,
    ground: Option<Res<WalkGround>>,
    cams: Query<(&Transform, &Projection), hex_render::post::GameCamera>,
) {
    let Some(uv) = focus.request.take() else {
        return;
    };
    if session.saved.is_none() || settings.dof == Dof::Off {
        info!("photo focus_at {uv}: ignored (photo mode off or DOF off)");
        return;
    }
    let Some((t, Projection::Perspective(p))) = cams.iter().next() else {
        return;
    };
    match pick_point(t, p.fov, p.aspect_ratio, uv, ground.as_deref()) {
        Some((hit, kind)) => {
            settings.focus_m = view_depth(t, hit).clamp(FOCUS_M.0, FOCUS_M.1);
            settings.focus_row = uv.y;
            focus.picks += 1;
            focus.point = Some(hit);
            focus.hit = Some(kind);
            info!(
                "photo focus_at {uv}: {kind} at {hit}, {:.2} m",
                settings.focus_m
            );
        }
        None => {
            focus.misses += 1;
            info!("photo focus_at {uv}: nothing under the pointer, focus kept");
        }
    }
}

/// Brings the camera's `DepthOfField` to `want`: written in place, inserted, or removed. It is a
/// post pass with its own pipelines, so adding it changes no mesh pipeline's bindings.
fn set_lens(
    commands: &mut Commands,
    cam: Entity,
    have: Option<&mut DepthOfField>,
    want: Option<Lens>,
) {
    match (have, want) {
        (Some(d), Some(l)) if Lens::of(d) != l => l.write(d),
        (Some(_), Some(_)) | (None, None) => {}
        (None, Some(l)) => {
            let mut d = DepthOfField::default();
            l.write(&mut d);
            commands.entity(cam).insert(d);
        }
        (Some(_), None) => {
            commands.entity(cam).remove::<DepthOfField>();
        }
    }
}

/// PNG size for an export: the window's logical size times `scale` (1, 2 or 4), refused above
/// `max_scale` or past the GPU's largest texture side (mockup S8.7 suggests the next scale down).
pub fn export_size(base: UVec2, scale: u32, max_dim: u32, max_scale: u32) -> Result<UVec2, String> {
    if !EXPORT_SCALES.contains(&scale) {
        return Err(format!("scale {scale}× is not one of 1×, 2× or 4×"));
    }
    if scale > max_scale {
        return Err(format!(
            "{scale}× is off on the web until it is tested for GPU memory. {max_scale}× is the largest."
        ));
    }
    if base.x == 0 || base.y == 0 {
        return Err("the window has no size".into());
    }
    let size = base * scale;
    if size.max_element() > max_dim {
        let hint = EXPORT_SCALES
            .iter()
            .rev()
            .find(|&&s| (base * s).max_element() <= max_dim)
            .map(|s| format!(" {s}× fits."))
            .unwrap_or_default();
        return Err(format!(
            "{} × {} is past this GPU's {max_dim} px texture limit.{hint}",
            size.x, size.y
        ));
    }
    Ok(size)
}

struct ExportJob {
    name: String,
    scale: u32,
    size: UVec2,
    image: Handle<Image>,
    window_target: RenderTarget,
    frames: u32,
}

/// Queued and running exports. One renders at a time.
#[derive(Resource, Default)]
pub struct PhotoExports {
    queue: VecDeque<(u32, String)>,
    job: Option<ExportJob>,
}

impl PhotoExports {
    pub fn push(&mut self, scale: u32, name: String) {
        self.queue.push_back((scale, name));
    }

    /// The running export's scale, else 1.
    pub fn scale(&self) -> u32 {
        self.job.as_ref().map_or(1, |j| j.scale)
    }

    fn state(&self) -> Value {
        match &self.job {
            Some(j) => {
                json!({ "name": j.name, "scale": j.scale, "width": j.size.x, "height": j.size.y })
            }
            None => Value::Null,
        }
    }
}

/// An uninitialised colour target the size of the export (no CPU copy of a 4× buffer).
pub(crate) fn target_image(size: UVec2) -> Image {
    let mut img = Image::new_uninit(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.usage =
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    img
}

/// Renders the game camera into an offscreen image at the export size for a few frames, captures
/// it to PNG, then hands the camera back to the window. The same camera entity renders, so every
/// pipeline and binding matches the on-screen view.
pub fn run_exports(
    mut commands: Commands,
    mut exports: ResMut<PhotoExports>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    limits: Option<Res<GpuLimits>>,
    mut cams: Query<&mut RenderTarget, hex_render::post::GameCamera>,
) {
    let exports = &mut *exports;
    if let Some(job) = &mut exports.job {
        job.frames += 1;
        if job.frames == EXPORT_WARM_FRAMES {
            let name = job.name.clone();
            capture::request_image(&mut commands, &job.name, job.image.clone(), move |res| {
                publish_event(&match res {
                    Ok(px) => GameEvent::PhotoExported {
                        name: name.clone(),
                        width: px.x,
                        height: px.y,
                    },
                    Err(reason) => GameEvent::PhotoExportFailed {
                        name: name.clone(),
                        reason,
                    },
                });
            });
        } else if job.frames > EXPORT_WARM_FRAMES {
            if let Some(mut target) = cams.iter_mut().next() {
                *target = job.window_target.clone();
            }
            images.remove(&job.image);
            exports.job = None;
        }
        return;
    }
    let Some((scale, name)) = exports.queue.pop_front() else {
        return;
    };
    let fail = |reason: String| {
        warn!("photo export {name}: {reason}");
        publish_event(&GameEvent::PhotoExportFailed {
            name: name.clone(),
            reason,
        });
    };
    let Some(mut target) = cams.iter_mut().next() else {
        return fail("no camera".into());
    };
    let Ok(window) = windows.single() else {
        return fail("no window".into());
    };
    let base = UVec2::new(
        window.width().round() as u32,
        window.height().round() as u32,
    );
    let max_dim = limits.map_or(8192, |l| l.max_texture_dimension_2d);
    let size = match export_size(base, scale, max_dim, MAX_EXPORT_SCALE) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    info!(
        "photo export {name}: {}x{} ({scale}x of {}x{})",
        size.x, size.y, base.x, base.y
    );
    let image = images.add(target_image(size));
    // With no camera on the window, Bevy 0.20 acquires and presents no swap-chain texture for it,
    // so the window keeps its last frame until the camera comes back (no backdrop flash, A14).
    // Another camera targeting the window during the job would break that.
    let window_target = std::mem::replace(&mut *target, RenderTarget::Image(image.clone().into()));
    exports.job = Some(ExportJob {
        name,
        scale,
        size,
        image,
        window_target,
        frames: 0,
    });
}

/// The `photo` object of the state JSON.
pub fn state_json(
    s: &PhotoSettings,
    session: &PhotoSession,
    exports: &PhotoExports,
    focus: &PhotoFocus,
    paused: bool,
    sim_ticks: u64,
    limits: Option<&GpuLimits>,
) -> Value {
    let r = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
    json!({
        "on": session.saved.is_some(),
        "dof": s.dof,
        "focus": r(s.focus_m),
        "focus_row": (f64::from(s.focus_row) * 1000.0).round() / 1000.0,
        "focus_picks": focus.picks,
        "focus_misses": focus.misses,
        "focus_point": focus.point.map(|p| [r(p.x), r(p.y), r(p.z)]),
        "focus_hit": focus.hit,
        "aperture": r(s.aperture),
        "exposure": r(s.exposure_ev),
        "fov": r(s.fov_deg),
        "roll": r(s.roll_deg),
        "pause_agents": s.pause_agents,
        "agents_paused": paused,
        "sim_ticks": sim_ticks,
        "exporting": exports.state(),
        "max_texture": limits.map(|l| l.max_texture_dimension_2d),
    })
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use hex_render::{ActiveScenario, Scenario};

    use super::*;
    use crate::actions::Action;
    use crate::sim::CarSim;

    #[test]
    fn export_size_is_the_window_times_the_scale() {
        let base = UVec2::new(1440, 900);
        assert_eq!(export_size(base, 1, 8192, 4), Ok(UVec2::new(1440, 900)));
        assert_eq!(export_size(base, 2, 8192, 4), Ok(UVec2::new(2880, 1800)));
        assert_eq!(export_size(base, 4, 8192, 4), Ok(UVec2::new(5760, 3600)));
        assert!(export_size(base, 3, 8192, 4).is_err(), "only 1, 2 and 4");
        assert!(export_size(UVec2::ZERO, 1, 8192, 4).is_err());
    }

    #[test]
    fn export_past_the_texture_limit_is_refused_with_the_scale_that_fits() {
        let e = export_size(UVec2::new(2560, 1440), 4, 8192, 4).unwrap_err();
        assert!(e.contains("10240 × 5760") && e.contains("2× fits"), "{e}");
        assert_eq!(
            export_size(UVec2::new(2560, 1440), 2, 8192, 4),
            Ok(UVec2::new(5120, 2880))
        );
    }

    #[test]
    fn the_web_cap_refuses_4x_and_keeps_2x() {
        let base = UVec2::new(1280, 800);
        let e = export_size(base, 4, 16384, 2).unwrap_err();
        assert!(
            e.contains("4× is off on the web") && e.contains("2×"),
            "{e}"
        );
        assert_eq!(export_size(base, 2, 16384, 2), Ok(UVec2::new(2560, 1600)));
        assert_eq!(MAX_EXPORT_SCALE, 4, "native keeps 4×");
    }

    #[test]
    fn patch_clamps_to_the_slider_ranges() {
        let mut s = PhotoSettings::default();
        s.apply(&PhotoPatch {
            dof: Some(Dof::Manual),
            focus: Some(0.0),
            aperture: Some(100.0),
            exposure: Some(f32::NAN),
            fov: Some(120.0),
            roll: Some(-90.0),
            pause_agents: Some(false),
        });
        assert_eq!(s.dof, Dof::Manual);
        assert_eq!((s.focus_m, s.aperture, s.exposure_ev), (1.0, 22.0, 0.0));
        assert_eq!(
            (s.fov_deg, s.roll_deg, s.pause_agents),
            (100.0, -45.0, false)
        );
    }

    #[test]
    fn aperture_maps_to_tilt_strength() {
        assert_eq!(aperture_strength(1.4), 1.0);
        assert_eq!(aperture_strength(22.0), 0.0);
        assert!(aperture_strength(2.8) > aperture_strength(8.0));
    }

    #[test]
    fn manual_dof_takes_the_panel_and_tilt_uses_the_shared_kernel() {
        let snap = CameraSnapshot {
            transform: Transform::from_xyz(0.0, 40.0, 60.0).looking_at(Vec3::ZERO, Vec3::Y),
            fov: 45f32.to_radians(),
            ev100: Some(10.0),
            lens: Some(Lens {
                focal_distance: 900.0,
                aperture_f_stops: 8.0,
                sensor_height: 0.01866,
                max_coc_px: 64.0,
            }),
            tod_ev100: 0.0,
        };
        let mut s = PhotoSettings {
            dof: Dof::Manual,
            focus_m: 20.0,
            aperture: 2.8,
            exposure_ev: 1.0,
            ..default()
        };
        let l = look(&s, &snap, *snap.transform.forward(), 4);
        let lens = l.lens.unwrap();
        assert_eq!((lens.focal_distance, lens.aperture_f_stops), (20.0, 2.8));
        assert_eq!(
            lens.max_coc_px, 256.0,
            "a 4× export keeps the on-screen blur"
        );
        assert_eq!(l.ev100, Some(9.0), "+1 EV is one stop brighter");
        assert!(l.tilt.is_none());
        s.dof = Dof::Tilt;
        let l = look(&s, &snap, *snap.transform.forward(), 1);
        assert_eq!(
            l.lens, snap.lens,
            "the lens stays at the game camera's far focus"
        );
        assert_eq!(l.tilt.unwrap().focus_m, 20.0);
        s.dof = Dof::Off;
        assert!(look(&s, &snap, *snap.transform.forward(), 1).tilt.is_none());
    }

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(GameState::new(1))
            .init_resource::<PhotoSession>()
            .init_resource::<PhotoSettings>()
            .init_resource::<PhotoExports>()
            .init_resource::<AgentsPaused>()
            .insert_resource(ActiveScenario(Scenario::Play));
        let game = GameState::new(1);
        let cars = CarSim::new(&game.world, &game.catalog);
        app.insert_resource(cars);
        let t = Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::new(4.0, 0.0, 0.0), Vec3::Y);
        app.world_mut().spawn((
            Camera3d::default(),
            t,
            Projection::Perspective(PerspectiveProjection::default()),
            Exposure { ev100: 12.0 },
            DepthOfField {
                focal_distance: 900.0,
                aperture_f_stops: 8.0,
                ..default()
            },
        ));
        app
    }

    fn camera(app: &mut App) -> (Transform, f32, f32, Lens) {
        let mut q = app
            .world_mut()
            .query::<(&Transform, &Projection, &Exposure, &DepthOfField)>();
        let (t, p, e, d) = q.single(app.world()).unwrap();
        let Projection::Perspective(p) = p else {
            unreachable!()
        };
        (*t, p.fov, e.ev100, Lens::of(d))
    }

    fn act(app: &mut App, a: Action) {
        if a.is_camera() {
            let mut q = app.world_mut().query::<&mut Transform>();
            let mut t = q.single_mut(app.world_mut()).unwrap();
            *t = crate::camera::apply(*t, &a);
        } else {
            app.world_mut().resource_mut::<GameState>().apply(a);
        }
        app.world_mut().run_system_once(sync).unwrap();
    }

    /// Photo mode holds the exposure it entered with plus the panel's stops, but the time of day
    /// keeps moving it: entered at noon, a jump to midnight lowers `ev100` by the night offset
    /// (`atmosphere(0).ev100_offset`, opening the exposure for the dim night), and leaving gives the
    /// orbit camera the night exposure, not noon's.
    #[test]
    fn photo_exposure_follows_the_time_of_day() {
        use hex_render::hooks::{TimeOfDay, atmosphere};
        let mut app = app();
        app.insert_resource(TimeOfDay::default());
        act(&mut app, Action::TogglePhoto);
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                exposure: Some(1.0),
                ..default()
            });
        app.world_mut().run_system_once(sync).unwrap();
        assert_eq!(
            camera(&mut app).2,
            12.0 - 1.0,
            "noon: entry exposure less the panel's stop"
        );
        let night = atmosphere(0.0).ev100_offset;
        assert!(night < -1.0, "the night offset opens the exposure");
        app.world_mut().resource_mut::<TimeOfDay>().set_hour(0.0);
        app.world_mut().run_system_once(sync).unwrap();
        assert_eq!(camera(&mut app).2, 12.0 + night - 1.0);
        app.world_mut().run_system_once(sync).unwrap();
        assert_eq!(
            camera(&mut app).2,
            12.0 + night - 1.0,
            "steady while the hour holds"
        );
        act(&mut app, Action::ExitPhoto);
        assert_eq!(
            camera(&mut app).2,
            12.0 + night,
            "the orbit camera gets night's exposure back"
        );
    }

    #[test]
    fn enter_frees_the_camera_and_exit_restores_the_orbit_camera() {
        let mut app = app();
        let before = camera(&mut app);
        act(&mut app, Action::TogglePhoto);
        assert!(app.world().resource::<PhotoSession>().saved.is_some());
        assert!(
            app.world().resource::<AgentsPaused>().0,
            "entering pauses agents"
        );
        let entered = camera(&mut app).0;
        assert_eq!(entered.translation, before.0.translation);
        assert!(
            entered.rotation.angle_between(before.0.rotation) < 1e-4,
            "entering never jumps the view"
        );
        let focus = app.world().resource::<PhotoSettings>().focus_m;
        assert!(
            (focus
                - before
                    .0
                    .translation
                    .distance(crate::camera::focus(&before.0)))
            .abs()
                < 1e-3
        );
        assert!(
            app.world().get_resource::<TiltOverride>().is_some(),
            "tilt preset by default"
        );

        // Fly, look, a scripted camera move, and every panel value.
        act(&mut app, Action::Fly(Vec3::new(3.0, -10.0, 25.0)));
        act(&mut app, Action::Look(Vec2::new(200.0, 80.0)));
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Manual),
                focus: Some(12.0),
                aperture: Some(1.4),
                exposure: Some(1.5),
                fov: Some(70.0),
                roll: Some(10.0),
                pause_agents: None,
            });
        app.world_mut().run_system_once(sync).unwrap();
        let during = camera(&mut app);
        assert_ne!(during.0.translation, before.0.translation);
        assert!((during.1 - 70f32.to_radians()).abs() < 1e-5);
        assert_eq!(during.2, 12.0 - 1.5);
        assert_eq!(during.3.focal_distance, 12.0);
        assert!(
            app.world().get_resource::<TiltOverride>().is_none(),
            "manual drops the preset"
        );
        let roll = during.0.up().dot(Vec3::Y);
        assert!(roll < 0.999, "roll tilts the horizon");

        act(&mut app, Action::ExitPhoto);
        assert_eq!(
            camera(&mut app),
            before,
            "orbit camera, FOV, exposure and lens restored"
        );
        assert!(app.world().resource::<PhotoSession>().saved.is_none());
        assert!(
            !app.world().resource::<AgentsPaused>().0,
            "exiting resumes agents"
        );
        assert!(app.world().get_resource::<TiltOverride>().is_none());
        // Esc outside photo mode does nothing.
        act(&mut app, Action::ExitPhoto);
        assert!(!app.world().resource::<GameState>().photo_mode);
    }

    fn cam45() -> Transform {
        Transform::from_xyz(0.0, 40.0, 60.0).looking_at(Vec3::new(0.0, 0.0, 0.0), Vec3::Y)
    }

    #[test]
    fn a_centre_click_on_flat_ground_focuses_where_entering_does() {
        let t = cam45();
        let (hit, kind) = pick_point(&t, 45f32.to_radians(), 1.6, Vec2::splat(0.5), None).unwrap();
        assert_eq!(kind, "ground");
        assert!(hit.distance(focus(&t)) < 0.05, "{hit} vs {}", focus(&t));
        assert!((view_depth(&t, hit) - t.translation.distance(focus(&t))).abs() < 0.05);
    }

    #[test]
    fn an_off_centre_click_focuses_at_view_depth_not_ray_length() {
        let t = cam45();
        let (fov, aspect) = (45f32.to_radians(), 1.6);
        // Lower right: nearer ground than the centre, and off the optical axis.
        let uv = Vec2::new(0.85, 0.8);
        let hit = pick_point(&t, fov, aspect, uv, None).unwrap().0;
        assert!(hit.y.abs() < 1e-3, "on the plane: {hit}");
        let depth = view_depth(&t, hit);
        let along = hit.distance(t.translation);
        assert!(
            depth < along - 0.5,
            "view depth {depth} is shorter than the ray {along}"
        );
        assert!(depth < view_depth(&t, focus(&t)), "a lower row is nearer");
        // The hit projects back onto the clicked pixel.
        let v = t.compute_affine().inverse().transform_point3(hit);
        let k = (fov * 0.5).tan();
        let back = Vec2::new(
            (v.x / -v.z / (k * aspect) + 1.0) * 0.5,
            (1.0 - v.y / -v.z / k) * 0.5,
        );
        assert!(back.distance(uv) < 1e-3, "{back} vs {uv}");
        // Roll turns the ray with the view.
        let rolled = Transform {
            rotation: t.rotation * Quat::from_rotation_z(0.3),
            ..t
        };
        let r = pick_point(&rolled, fov, aspect, uv, None).unwrap().0;
        assert!(
            r.distance(hit) > 1.0,
            "the rolled view's pixel lands elsewhere"
        );
    }

    #[test]
    fn a_click_above_the_horizon_misses() {
        let t = Transform::from_xyz(0.0, 10.0, 0.0).looking_to(Vec3::NEG_Z, Vec3::Y);
        let fov = 45f32.to_radians();
        assert!(pick_point(&t, fov, 1.6, Vec2::new(0.5, 0.2), None).is_none());
        let below = pick_point(&t, fov, 1.6, Vec2::new(0.5, 0.9), None)
            .unwrap()
            .0;
        assert!(view_depth(&t, below) > 10.0);
    }

    #[test]
    fn the_march_meets_a_raised_surface_and_skips_gaps() {
        let ray = Ray3d::new(
            Vec3::new(0.0, 10.0, 0.0),
            Dir3::new(Vec3::new(1.0, -0.2, 0.0)).unwrap(),
        );
        // A 7 m block between x = 20 and 30 over flat ground, nothing drawn past x = 60.
        let top = |p: Vec2| match p.x {
            x if (20.0..30.0).contains(&x) => Some(7.0),
            x if x < 60.0 => Some(0.0),
            _ => None,
        };
        let hit = march(ray, 500.0, top).unwrap();
        assert!(
            (hit.x - 20.0).abs() < 0.05 && (hit.y - 6.0).abs() < 0.05,
            "the block's near face: {hit}"
        );
        let past = Ray3d::new(
            Vec3::new(0.0, 20.0, 0.0),
            Dir3::new(Vec3::new(1.0, -0.2, 0.0)).unwrap(),
        );
        assert!(
            march(past, 500.0, top).is_none(),
            "lands past the drawn ground"
        );
        // A camera under the surface (in a wall) looks out before it can land.
        let inside = Ray3d::new(
            Vec3::new(25.0, 2.0, 0.0),
            Dir3::new(Vec3::new(1.0, 0.05, 0.0)).unwrap(),
        );
        let out = Ray3d::new(
            Vec3::new(25.0, 2.0, 0.0),
            Dir3::new(Vec3::new(1.0, -0.1, 0.0)).unwrap(),
        );
        assert!(march(inside, 25.0, top).is_none());
        assert!(march(out, 100.0, top).is_some_and(|h| h.x > 30.0));
    }

    fn click(app: &mut App, uv: [f32; 2]) {
        app.world_mut().resource_mut::<PhotoFocus>().request = Some(Vec2::from(uv));
        app.world_mut().run_system_once(focus_pick).unwrap();
        app.world_mut().run_system_once(sync).unwrap();
    }

    #[test]
    fn a_click_moves_the_tilt_band_and_focus_and_off_ignores_it() {
        let mut app = app();
        app.init_resource::<PhotoFocus>();
        act(&mut app, Action::TogglePhoto);
        let entered = *app.world().resource::<PhotoSettings>();
        assert_eq!(entered.focus_row, 0.5);
        click(&mut app, [0.5, 0.85]);
        let near = *app.world().resource::<PhotoSettings>();
        assert_eq!(near.focus_row, 0.85);
        assert!(
            near.focus_m < entered.focus_m,
            "{} < {}",
            near.focus_m,
            entered.focus_m
        );
        let o = *app.world().resource::<TiltOverride>();
        assert_eq!((o.focus_uv_y, o.focus_m), (0.85, near.focus_m));
        assert_eq!(app.world().resource::<PhotoFocus>().picks, 1);
        click(&mut app, [0.5, 0.2]);
        let far = *app.world().resource::<PhotoSettings>();
        assert!(far.focus_m > entered.focus_m && far.focus_row == 0.2);
        // The Focus distance slider takes the focus back: the band returns to the centre.
        let mut s = far;
        s.apply(&PhotoPatch {
            focus: Some(30.0),
            ..Default::default()
        });
        assert_eq!((s.focus_m, s.focus_row), (30.0, 0.5));
        // A click on the sky keeps the focus.
        act(&mut app, Action::Look(Vec2::new(0.0, -400.0)));
        click(&mut app, [0.5, 0.0]);
        let f = app.world().resource::<PhotoFocus>();
        assert_eq!((f.picks, f.misses), (2, 1));
        assert_eq!(*app.world().resource::<PhotoSettings>(), far);
        act(&mut app, Action::Look(Vec2::new(0.0, 400.0)));
        // Manual takes the depth (the lens has no band).
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Manual),
                ..default()
            });
        click(&mut app, [0.3, 0.7]);
        let m = *app.world().resource::<PhotoSettings>();
        assert!(m.focus_m < far.focus_m);
        let lens = camera(&mut app).3;
        assert_eq!(lens.focal_distance, m.focus_m);
        // Off: the click does nothing.
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Off),
                ..default()
            });
        click(&mut app, [0.5, 0.85]);
        assert_eq!(app.world().resource::<PhotoSettings>().focus_m, m.focus_m);
        assert_eq!(app.world().resource::<PhotoFocus>().picks, 3);
        // Leaving and entering again puts the band back on the optical axis.
        act(&mut app, Action::TogglePhoto);
        act(&mut app, Action::TogglePhoto);
        assert_eq!(app.world().resource::<PhotoSettings>().focus_row, 0.5);
        // Outside photo mode a click does nothing.
        act(&mut app, Action::TogglePhoto);
        click(&mut app, [0.5, 0.85]);
        assert_eq!(app.world().resource::<PhotoFocus>().picks, 3);
    }

    #[test]
    fn manual_dof_adds_the_lens_to_a_camera_without_one_and_exit_takes_it_off() {
        let mut app = app();
        let cam = app
            .world_mut()
            .query_filtered::<Entity, With<Camera3d>>()
            .single(app.world())
            .unwrap();
        app.world_mut().entity_mut(cam).remove::<DepthOfField>();
        let has_dof = |app: &App| app.world().get::<DepthOfField>(cam).is_some();
        act(&mut app, Action::TogglePhoto);
        assert!(!has_dof(&app), "the tilt preset adds no lens");
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Manual),
                focus: Some(20.0),
                ..default()
            });
        app.world_mut().run_system_once(sync).unwrap();
        let d = app
            .world()
            .get::<DepthOfField>(cam)
            .expect("manual inserts the lens");
        assert_eq!(d.focal_distance, 20.0);
        assert_eq!(
            d.sensor_height,
            DepthOfField::default().sensor_height * MINIATURE_SENSOR
        );
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Off),
                ..default()
            });
        app.world_mut().run_system_once(sync).unwrap();
        assert!(!has_dof(&app), "off takes it away");
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                dof: Some(Dof::Manual),
                ..default()
            });
        app.world_mut().run_system_once(sync).unwrap();
        assert!(has_dof(&app));
        act(&mut app, Action::TogglePhoto);
        assert!(!has_dof(&app), "exit leaves the camera as it was");
    }

    #[test]
    fn paused_agents_do_not_tick_and_resume_on_exit() {
        let mut app = app();
        let ticks = |app: &App| app.world().resource::<CarSim>().ticks();
        app.world_mut().run_system_once(crate::sim::tick).unwrap();
        assert_eq!(ticks(&app), 1);
        act(&mut app, Action::TogglePhoto);
        for _ in 0..3 {
            app.world_mut().run_system_once(crate::sim::tick).unwrap();
        }
        assert_eq!(ticks(&app), 1, "the car sim holds while paused");
        app.world_mut()
            .resource_mut::<PhotoSettings>()
            .apply(&PhotoPatch {
                pause_agents: Some(false),
                ..default()
            });
        app.world_mut().run_system_once(sync).unwrap();
        assert!(
            !app.world().resource::<AgentsPaused>().0,
            "the panel's switch lets them run"
        );
        act(&mut app, Action::TogglePhoto);
        app.world_mut().run_system_once(crate::sim::tick).unwrap();
        assert_eq!(ticks(&app), 2, "resumed after exit");
    }
}
