// Kit pieces (crates/hex-render/src/kit_material.rs). StandardMaterial + KitExt (bindings 100-105).
// A tileable set is bound in StandardMaterial's base_color / normal_map / metallic_roughness slots
// and sampled at world-space UVs (crates/hex-render/src/kit_common.wesl), so the extension adds only one sampled texture
// (masks). kit_prepass.wesl writes the same tiled normal into the normal prepass.
import bevy_pbr::render::{
    pbr_bindings,
    pbr_types,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};
@if(!KIT_INSTANCED)
import bevy_pbr::render::mesh_functions;
@if(KIT_INSTANCED)
import bevy_pbr::render::{mesh_types, pbr_functions};
@if(KIT_INSTANCED)
import hex_render::kit_instances;
import hex_render::{kit_common, hooks, water_common, shelter, person_motion};
import hex_render::weather::receiver_direct_scale;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as vb,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// Dry sand's mean linear albedo (plaster set times the beach_sand tint) over the coast seabed's
// (gravel set times the beach_seabed tint), per channel; kit_material.rs holds it to the PNGs and
// the manifest.
const DRY_SAND_OVER_SEABED: vec3<f32> = vec3(1.8285, 1.8762, 1.953);
// The most of a conifer needle the lying snow covers. The needle cards face broadly upward, so the
// cover spreads over most of the crown: past about 0.3 the crown reads white, not green under snow
// (MiniMac review, 2026-12-20).
const NEEDLE_SNOW: f32 = 0.2;
// The share of a wildflower the lying snow covers per unit of snow, on every face: at the default
// winter cover (0.85) the clump is 85% snow and nearly vanishes into it (owner SQ2 O2, 2026-12-22;
// 0.75 left grey tufts).
const WILDFLOWER_SNOW: f32 = 1.0;
// The dull straw a wildflower's petals fade to under snow, per unit of their luminance.
const WILDFLOWER_DULL: vec3<f32> = vec3(1.05, 0.95, 0.75);
// hex_render::hooks SEASON_AUTUMN_STRAW, the grasses' and crops' autumn index, and SEASON_WINTER_STRAW, theirs and
// the willows' winter one.
const STRAW_INDEX: u32 = 8u;
const WINTER_STRAW_INDEX: u32 = 9u;
// The film of water on the swamp's open peat, as a reflectance (F0 = 0.16 r^2); its roughness, of which the peat's
// own keeps PEAT_GRAIN; how far it levels the peat's relief; and its tint, which takes the blue out of the mirrored
// sky (on brown peat it would read as purple). The film lies evenly: a film that follows the peat's roughness, or
// one much brighter, breaks into pale specks toward the sun that read as dry litter.
const PEAT_FILM: f32 = 0.24;
const PEAT_FILM_ROUGH: f32 = 0.44;
const PEAT_GRAIN: f32 = 0.35;
const PEAT_SMOOTH: f32 = 0.55;
const PEAT_FILM_TINT: vec3<f32> = vec3(1.0, 0.90, 0.72);
// Rain stands in the peat's hollows, level and smooth. An even film over all of it would read as dry dust.
const PEAT_PUDDLE: vec3<f32> = vec3(2.45, 2.36, 2.18);
const PEAT_PUDDLE_ROUGH: f32 = 0.14;
// How far a straw texel goes to its luminance before the tint: at 1 the wheat would lose its gold
// for the reeds' pale straw; at 0.75 its red over green is 1.69 against summer's 1.59, a
// slightly warmer gold.
const STRAW_DESATURATE: f32 = 0.75;

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var masks_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var masks_sampler: sampler;

// The shared weather buffer (hex_render::receivers `kit_weather_buffer`, `KIT_WEATHER`): the
// receivers' cloud uniform, and the surface word (x: hex_render::surface_weather `snow()`, the one
// owner of the snow lying on the world; y: the rain's wetness; z: the season tint's strength,
// hex_render::season `SeasonLook::tint`, and w: the share of the old season still showing while a season
// turns, `SeasonTurn::left`; both read only by a season-tinted instance). x and y are 0 in
// summer under a clear sky over a dry surface.
struct KitWeather {
    cloud: vec4<f32>,
    surface: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<storage, read> kit_weather: KitWeather;

// A foliage texel in the season of index `season` (0 is summer and leaves it alone). Out of season a
// blossom slot shifts each texel by its `blossom` coverage x (leaf - flower) before the tint.
fn seasoned(texel: vec3<f32>, blossom: f32, season: u32) -> vec3<f32> {
    var c = texel;
    if (season != 0u) {
        if (!hooks::blossom_shown(season)) {
            c = max(c.rgb + blossom * kit_common::kit.blossom.rgb, vec3(0.0));
        }
        // Grasses and crops (FLAG_STRAW) in autumn: the texel goes most of the way to its own
        // luminance before the straw tint, so green reeds and marram turn straw and the wheat
        // stays gold (owner SQ3 O1). They and the willows do the same in winter (owner WLQ5 O1,
        // FLQ1 O1).
        if ((kit_common::kit.flags & kit_common::FLAG_STRAW) != 0u && (season == STRAW_INDEX || season == WINTER_STRAW_INDEX)) {
            let grey = vec3(dot(c, vec3(0.2126, 0.7152, 0.0722)));
            // The tint dial scales it too, so `season_tint=0` still shows summer's colours.
            c = mix(c, grey, min(STRAW_DESATURATE * kit_weather.surface.z, 1.0));
        }
        // The tint's strength is a review dial (`season_tint=`, kit_weather.surface.z): 1 the
        // authored tint, 0 summer's colours. Past 1 a strong channel cut would go negative. The
        // autumn red boost would lift bright slots (wheat, petals) past an albedo of 1.
        let tint = max(mix(vec3(1.0), hooks::season_tint(season), kit_weather.surface.z), vec3(0.0));
        c = min(c * tint, vec3(1.0));
    }
    return c;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // A LOD in its VisibilityRange cross-fade band keeps the pixels its dither pattern gives it, the
    // pattern kit_prepass.wesl writes depth with, so the band never draws both LODs in colour.
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    // Foliage (an alpha-masked, double-sided slot such as leaf cards) shades its back faces with the
    // front normal: the card normals are authored as one rounded canopy (spherical-normal transfer),
    // and Bevy's back-face flip would turn half of them away from the sky (hero oak look pass).
    let flags = pbr_bindings::material.flags;
    let foliage = (flags & pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS)
        == pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK;
    var pbr_input = pbr_input_from_standard_material(in, is_front || foliage);
    // A coalesced slot group (FLAG_SLOT_COLORS): pbr_input_from_standard_material already took
    // COLOR_0 RGB, the vertex's slot colour, as the base colour under the white material. On
    // opaque slots of differing roughness COLOR_0 A is the slot roughness over the material's 1
    // (the alpha it also multiplied in is reset to 1 by the opaque alpha_discard below).
    @if(VERTEX_COLORS) {
    if ((kit_common::kit.flags & kit_common::FLAG_VERTEX_ROUGHNESS) != 0u) {
        pbr_input.material.perceptual_roughness *= in.color.a;
    }
    }
    // The instanced path binds kit records where bevy's per-mesh uniform sits, so the mesh flags
    // pbr_fragment read from `mesh[instance_index]` are record bytes. Restore what a kit entity
    // gets (a shadow receiver with a positive-determinant transform: kit records never mirror)
    // and redo the winding-dependent normal with them.
    @if(KIT_INSTANCED) {
    pbr_input.flags = mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT
        | mesh_types::MESH_FLAGS_SIGN_DETERMINANT_MODEL_3X3_BIT;
    let double_sided = (flags & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
    pbr_input.world_normal = pbr_functions::prepare_world_normal(
        in.world_normal,
        double_sided,
        is_front || foliage,
    );
    // Only a double-sided slot's N depends on the winding; single-sided pieces keep bevy's
    // normal-mapped N.
    @if(!LOAD_PREPASS_NORMALS) {
    if (double_sided) {
        pbr_input.N = normalize(pbr_input.world_normal);
    }
    }
    }

    // The swamp's open peat (0 on every other ground): wet through, so a film of water lies on it.
    var peat = 0.0;
    var hollow = 0.0;
    if (kit_common::tileable()) {
        // pbr_input sampled the tile textures at UV0; base color, roughness, metallic and N are
        // all replaced here from the world-space samples (the prepass does the same for N).
        let f = kit_common::tile_frame(in.world_normal, in.world_position.xyz);
        var albedo = textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, f.uv);
        let orm = textureSample(pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, f.uv);
        let factor = pbr_bindings::material.base_color;
        var tint = vec3(1.0);
        // The swamp's ground reads its noises once, for its colour and its normal.
        let boggy = (kit_common::kit.flags & kit_common::FLAG_BOG) != 0u;
        var bog = kit_common::BogField(0.0, 0.0, vec2(0.0));
        var n: vec3<f32>;
        if (boggy) {
            bog = kit_common::bog_field(in.world_position.xz);
            n = kit_common::bog_normal(kit_common::set_normal(f), bog);
        } else {
            n = kit_common::tiled_normal(f);
        }
        if ((kit_common::kit.flags & kit_common::FLAG_MOTTLE) != 0u) {
            albedo = vec4(kit_common::mottle(albedo.rgb, in.world_position.xz), albedo.a);
        }
        // The set's own ground, for FLAG_OLD_SNOW below.
        let ground = albedo.rgb;
        let ground_n = n;
        // COLOR_0 on a tileable slot (the river mouth fan, scripts/blender/kit/_mouth.py): rgb scales
        // the slot tint and a is the detail weight, so slots of different sets can meet at one colour.
        // At a = 0 the set shows its mean (the top mip of the same texture, no added binding) and no
        // normal relief. The bound set must carry a full mip chain (the BC7 and ASTC families do).
        // A coalesced group's COLOR_0 is only the slot colour: no detail weight.
        @if(VERTEX_COLORS) {
            tint = select(in.color.rgb, vec3(1.0), boggy);
            if (!kit_common::slot_colors()) {
                if (!boggy) {
                    let mean = textureSampleLevel(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, f.uv, 16.0);
                    albedo = vec4(mix(mean.rgb, albedo.rgb, in.color.a), albedo.a);
                }
                n = kit_common::detail_normal(f, n, in.color.a);
            }
        }
        var base = factor.rgb * tint * albedo.rgb;
        var rough = orm.g;
        var metal = orm.b;
        @if(VERTEX_COLORS) {
        if (boggy) {
            let ground = kit_common::bog(albedo.rgb, orm.rgb, bog, in.color, in.world_position.xz);
            base = ground.color;
            rough = ground.rough;
            metal = 0.0;
            peat = ground.peat;
            hollow = ground.hollow;
        }
        }
        // The dark grass outside the swamp's peat: its moss spills over in places.
        @if(VERTEX_COLORS) {
        if ((kit_common::kit.flags & kit_common::FLAG_BOG_RIM) != 0u) {
            let p = in.world_position.xz;
            let field = kit_common::bog_field(p);
            let spill = kit_common::bog_spill(field, in.color.a, p);
            base = mix(base, kit_common::bog_edge_moss(field), spill);
            rough = mix(rough, 0.94, spill);
        }
        }
        // Old snow (the tundra's patches): a sheet of the moss it lies on, white where `old_snow` leaves it
        // (COLOR_0 A runs from 0 at its middle to 1 at its rim), greyer where it is thin. It goes back to the
        // moss as the season's snow covers both, so the cover shows no outline of the patch.
        @if(VERTEX_COLORS) {
        if ((kit_common::kit.flags & kit_common::FLAG_OLD_SNOW) != 0u) {
            let p = in.world_position.xz;
            let deep = kit_common::old_snow(1.0 - in.color.a, p);
            let lies = smoothstep(0.40, 0.62, deep) * (1.0 - smoothstep(0.0, 0.6, max(kit_weather.surface.x, kit_common::kit.snow)));
            let thin = smoothstep(0.45, 0.95, deep);
            base = mix(ground, mix(vec3(0.66, 0.67, 0.65), vec3(0.88, 0.90, 0.93), thin), lies);
            n = normalize(mix(ground_n, f.N, 0.85 * lies));
            rough = mix(orm.g, 0.6, lies);
        }
        }
        pbr_input.material.base_color = vec4(base, factor.a);
        pbr_input.material.perceptual_roughness = rough;
        pbr_input.material.metallic = metal;
        pbr_input.N = n;
    }

    // Live wet band on coast-bed sand (FLAG_WET_BAND, docs/kit/water-contract.md §3): the look-dev
    // placeholder bed's band (water_terrain.wesl) on the water surface's swash at the same world
    // point, so the soaked line follows the run-up. Damp sand darkens and glosses up to 0.32-0.40 m
    // above the water; sand the swash reaches is wetter still. The slot's own tint is dry sand
    // (owner, 2026-10-14), so the band owns the whole gradient, as the placeholder darkens its sand.
    var shore_wet = 0.0;
    if ((kit_common::kit.flags & kit_common::FLAG_WET_BAND) != 0u) {
        let wp = in.world_position.xyz;
        let y = wp.y - water_common::COAST_WATER_Y;
        let shore = water_common::coast_shore(y);
        let reach = kit_common::kit.wash_amp * water_common::swash(shore, kit_common::kit.water_time);
        // Run-up holds only on faces flat enough to keep it: cliff walls and steep banks stay dry,
        // so the band doesn't crawl up every exposed coast side (owner, 2026-10-18).
        let hold = smoothstep(0.3, 0.6, in.world_normal.y);
        let damp = 1.0 - smoothstep(0.0, 0.32 + 0.08 * water_common::value_noise(wp.xz / 7.0), y);
        let soaked = 1.0 - smoothstep(reach - 0.01, reach + 0.05, y);
        shore_wet = hold * clamp(max(damp * 0.75, soaked), 0.0, 1.0) * step(-0.02, y) + step(y, -0.02);
        // Drying trail (FLAG_WET_TRAIL, every tier but Low): the run-up covers its own soaked line,
        // so the band reads live where the wash has just left. Sand the swash reached in the last
        // two seconds or so is still soaked, darker and glossier than the damp band, and dries
        // back to it as the wash retreats: the band's reach a few past steps back on the same
        // clock, each fading with its age.
        var sheen = soaked;
        if ((kit_common::kit.flags & kit_common::FLAG_WET_TRAIL) != 0u) {
            for (var k = 1u; k <= 3u; k++) {
                let age = f32(k) * 0.6;
                let past = kit_common::kit.wash_amp * water_common::swash(shore, kit_common::kit.water_time - age);
                sheen = max(sheen, (1.0 - smoothstep(past - 0.02, past + 0.07, y)) * exp(-age / 1.1));
            }
        }
        sheen *= hold * step(-0.02, y);
        @if(VERTEX_COLORS) {
            if (!kit_common::slot_colors()) {
                shore_wet *= in.color.a;  // the detail weight fades the live band too (mouth fan banks)
                sheen *= in.color.a;
            }
        }
        var c = pbr_input.material.base_color;
        // The seabed slot starts at the water at rest (`_beach.py` `slot_of`), so the retreating
        // swash bares its gravel next to dry sand. Above the water and in the shallows it takes the
        // sand slot's dry tint instead, fading back to its gravel by 0.3 m deep, and then darkens
        // like the sand: the shore reads as one wet sand from the run-up to the water.
        if ((kit_common::kit.flags & kit_common::FLAG_WET_SEABED) != 0u) {
            // The sample (gravel set times the slot tint) rescaled by dry sand's mean over the
            // gravel set's: the bed keeps its grain at sand's colour and brightness. Below the
            // shallows the bed is its own gravel, untouched, as before the band reached it.
            // Wet sand is smooth: most of the gravel's grain goes to the set's mean (its top mip).
            let to_gravel = smoothstep(-0.02, -0.3, y);
            let tiled = kit_common::tile_frame(in.world_normal, wp);
            let mean = textureSampleLevel(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, tiled.uv, 16.0).rgb * pbr_bindings::material.base_color.rgb;
            let smooth_bed = mix(mean, c.rgb, 0.3) * DRY_SAND_OVER_SEABED;
            c = vec4(mix(smooth_bed, c.rgb, to_gravel), c.a);
            shore_wet *= 1.0 - to_gravel;
            sheen *= 1.0 - to_gravel;
        }
        pbr_input.material.base_color = vec4(c.rgb * mix(1.0, 0.55, shore_wet) * mix(1.0, 0.8 - kit_common::kit.trail_delta, sheen), c.a);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.18, shore_wet * step(-0.02, y));
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.09, sheen);
    }

    // §9.4 seasonal blossom (FLAG_BLOSSOM, docs/kit/hooks-contract.md): the unique ORM's A is
    // 1 - blossom coverage. Sampled here, in uniform control flow, and used only by a season that
    // hides blossom.
    var blossom = 0.0;
    @if(VERTEX_UVS_A) {
    if ((kit_common::kit.flags & kit_common::FLAG_BLOSSOM) != 0u) {
        blossom = 1.0 - textureSample(pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, in.uv).a;
    }
    }

    // §9.4 foliage seasonal tint: the instance's MeshTag is its season index. Untagged instances
    // (every MVP instance) read 0 and skip it. Out of season, a blossom slot shifts each texel by
    // its blossom coverage × (leaf - flower) before the tint, which also clears the blossom's share
    // of texels that filtering blends with leaf.
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    if ((kit_common::kit.flags & kit_common::FLAG_FOLIAGE) != 0u) {
        @if(KIT_INSTANCED) {
        let season = in.instance_index;
        }
        @else {
        let season = mesh_functions::get_tag(in.instance_index);
        }
        if (season != 0u) {
            let c = pbr_input.material.base_color;
            var look = seasoned(c.rgb, blossom, hooks::season_to(season));
            // While a season turns, the old season still shows by kit_weather.surface.w.
            if (kit_weather.surface.w > 0.0) {
                look = mix(look, seasoned(c.rgb, blossom, hooks::season_from(season)), kit_weather.surface.w);
            }
            pbr_input.material.base_color = vec4(look, c.a);
        }
    }
    }

    // §9.4 weather and night hooks (hex_render::hooks): zero at the fixed noon; `kit_hooks=` drives
    // them for verification. A slot without a masks map takes the uniform default, only while a
    // hook is on. Rain wets only what the wet band left dry, so wet sand never darkens twice. The
    // rain's live wetness (kit_weather.surface.y, hex_render::surface_weather) joins the static
    // value through hooks::live, the stronger of the two; a tunnel bore's interior
    // (FLAG_SHELTERED) keeps its static values. The live snow is the lying block below. Under a
    // shelter box (hex_render::shelter: a bridge deck, a viaduct arch, the station roof, a bore) the
    // live snow and wetness fade out by its cover, evaluated only while either is on.
    let sheltered = (kit_common::kit.flags & kit_common::FLAG_SHELTERED) != 0u;
    var surface = kit_weather.surface;
    if ((surface.x > 0.0 || surface.y > 0.0) && !sheltered) {
        surface = vec4(surface.xy * (1.0 - shelter::cover(in.world_position.xyz)), surface.zw);
    }
    let live = hooks::live(kit_common::kit.snow, kit_common::kit.wetness, surface, sheltered);
    // The masks' R for the lying snow below, read here: that block's condition varies per pixel with the
    // shelter's cover, and WebGPU rejects a textureSample outside uniform control flow (native does not).
    var snow_r = 1.0;
    @if(VERTEX_UVS_A) {
    if ((kit_common::kit.flags & kit_common::FLAG_MASKS) != 0u) {
        var m = textureSample(masks_texture, masks_sampler, in.uv);
        snow_r = m.r;
        // A townsperson's clothes (hex_render::person): masks B is the upper garment and the ORM's metallic
        // the lower one, both neutral grey about 0.5, and the person word picks their colours.
        if ((kit_common::kit.flags & kit_common::FLAG_PERSON) != 0u) {
            var word = 0u;
            @if(VERTEX_OUTPUT_INSTANCE_INDEX && !KIT_INSTANCED) {
            word = mesh_functions::get_tag(in.instance_index);
            }
            let dyed = mix(mix(vec3(1.0), 2.0 * person_motion::upper(word), m.b), 2.0 * person_motion::lower(word), pbr_input.material.metallic);
            let c = pbr_input.material.base_color;
            pbr_input.material.base_color = vec4(c.rgb * dyed, c.a);
            pbr_input.material.metallic = 0.0;
            m.b = 0.0;
        }
        pbr_input.diffuse_occlusion *= m.a;
        let cover = m.r * kit_common::kit.snow * smoothstep(0.55, 0.85, pbr_input.N.y);
        let c0 = mix(pbr_input.material.base_color.rgb, vec3(0.90, 0.92, 0.95), cover);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.55, cover);
        let wet = m.g * live.wetness * (1.0 - cover) * (1.0 - shore_wet);
        pbr_input.material.base_color = vec4(c0 * mix(1.0, 0.55, wet * (1.0 - peat)), pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, wet * (1.0 - peat));
        let filmed = peat * (1.0 - cover);
        if filmed > 0.0 {
            let rough = pbr_input.material.perceptual_roughness;
            let puddle = hollow * live.wetness;
            let film = mix(PEAT_FILM * PEAT_FILM_TINT, PEAT_PUDDLE, puddle);
            pbr_input.material.reflectance = mix(pbr_input.material.reflectance, film, filmed);
            pbr_input.N = normalize(mix(pbr_input.N, normalize(in.world_normal), filmed * mix(PEAT_SMOOTH, 0.97, puddle)));
            pbr_input.material.perceptual_roughness = mix(rough, mix(mix(PEAT_FILM_ROUGH, rough, PEAT_GRAIN) * (1.0 - 0.15 * live.wetness), PEAT_PUDDLE_ROUGH, puddle), filmed);
        }
        pbr_input.material.emissive = vec4(pbr_input.material.emissive.rgb + c0 * m.b * kit_common::kit.night * 4.0, pbr_input.material.emissive.a);
    }
    }
    if ((kit_common::kit.flags & kit_common::FLAG_MASKS) == 0u && hooks::any_on(kit_common::kit.snow, live.wetness, kit_common::kit.night)) {
        pbr_input = hooks::surface(pbr_input, hooks::NO_MASKS, kit_common::kit.snow, live.wetness * (1.0 - shore_wet), kit_common::kit.night);
    }
    // The season's and the weather's snow on the world (kit_weather.surface.x, less the shelter's
    // cover): the same up-facing cover as the snow hook above, on top of it, through the masks' R
    // where a slot has them. 0 outside winter with no snow fallen, so they run none of it; never
    // inside a tunnel bore.
    let lying = surface.x;
    if (lying > 0.0 && !sheltered) {
        var cover = snow_r * lying * smoothstep(0.55, 0.85, pbr_input.N.y);
        // Conifer needles (FLAG_FOLIAGE with FLAG_EVERGREEN) take a dusting capped so their green
        // still reads underneath (owner Q5), without the masks' R.
        let needles = kit_common::FLAG_FOLIAGE | kit_common::FLAG_EVERGREEN;
        if ((kit_common::kit.flags & needles) == needles) {
            cover = lying * NEEDLE_SNOW * smoothstep(0.3, 0.8, pbr_input.N.y);
        }
        // Wildflowers (FLAG_FOLIAGE with FLAG_WILDFLOWER) are buried and dulled by the snow
        // (owner SQ8 O2): their petal cards stand upright, so the up-facing cover missed them. The
        // petals lose their colour to a dull straw of their own brightness, and the snow covers
        // most of the clump whatever way a card faces, without the masks' R.
        let flowers = kit_common::FLAG_FOLIAGE | kit_common::FLAG_WILDFLOWER;
        if ((kit_common::kit.flags & flowers) == flowers) {
            let c = pbr_input.material.base_color.rgb;
            let dull = dot(c, vec3(0.2126, 0.7152, 0.0722)) * WILDFLOWER_DULL;
            pbr_input.material.base_color = vec4(mix(c, dull, min(lying * 1.5, 1.0)), pbr_input.material.base_color.a);
            cover = lying * WILDFLOWER_SNOW;
        }
        pbr_input.material.base_color = vec4(mix(pbr_input.material.base_color.rgb, vec3(0.90, 0.92, 0.95), cover), pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.55, cover);
    }

    // Canopy gaps (tree_hero_oak bakes roughness 1.0 on the dark dome between its baked leaves): the
    // shell is smooth there and SSAO cannot see the leaf depth, so F0 0.04 still drew a sky sheen at
    // roughness 1. Bevy reads F0 below 0.02 as baked specular occlusion (no Fresnel, no IBL specular),
    // so unique foliage fades reflectance to 0 over roughness 0.95-1.0, after snow and rain lowered
    // it. No other foliage slot reaches 0.95 (slot roughness <= 0.9, unique foliage ORM G <= 0.88).
    if ((kit_common::kit.flags & kit_common::FLAG_FOLIAGE) != 0u && !kit_common::tileable()) {
        pbr_input.material.reflectance *= 1.0 - smoothstep(0.95, 1.0, pbr_input.material.perceptual_roughness);
    }

    // Debug LOD tint on the instanced path (kit_instances' meta pad words; the per-entity path
    // swaps in a tint material instead). Colours are hex_play::debug::LOD_TINTS.
    @if(KIT_INSTANCED) {
    if (kit_instances::kit_meta._pad0 != 0u) {
        var tint = vec3(0.266, 0.004, 0.330);
        if (kit_instances::kit_meta._pad1 == 0u) {
            tint = vec3(0.991, 0.906, 0.145);
        } else if (kit_instances::kit_meta._pad1 == 1u) {
            tint = vec3(0.129, 0.569, 0.549);
        }
        let lin = pow(tint, vec3(2.2));
        pbr_input.material.base_color = vec4(lin, pbr_input.material.base_color.a);
        pbr_input.material.emissive = vec4(lin * 0.25, pbr_input.material.emissive.a);
    }
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    // Cloud shadow on this receiver (hex_render::weather): scales only the key light's direct term,
    // so the ambient, the emissives written above and the prepasses are untouched. 1 under clear
    // weather. Entity and instanced draws both run this branch.
    pbr_input.directional_shadow_factor *= receiver_direct_scale(
        in.world_position.xyz,
        vb::lights.directional_lights[0].direction_to_light,
        kit_weather.cloud,
    );
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
