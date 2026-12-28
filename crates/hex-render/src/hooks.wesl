// `hex_render::hooks`: the PRD §9.4 surface hooks (D7) for assets/shaders/kit_material.wesl and
// car_material.wesl (crates/hex-render/src/hooks.rs). Embedded like kit_common. Declares no bindings
// and samples nothing, so a hook never adds a sampled texture. `surface` serves slots without a masks
// map; the masked paths keep the owner-approved inline copy of the same math (tests/hooks/mod.rs
// holds all three to it). Every hook is inert at the MVP values (snow, wetness and night 0, season
// index 0), and the callers skip the paths that only exist for the hooks.
import bevy_pbr::render::pbr_types;

// The masks of a slot that binds no masks map: full snow accumulation on up-facing faces, full
// porosity, no night emitters and no AO. Callers use it only while a weather hook is on.
const NO_MASKS: vec4<f32> = vec4(1.0, 1.0, 0.0, 1.0);

fn any_on(snow: f32, wetness: f32, night: f32) -> bool {
    return snow > 0.0 || wetness > 0.0 || night > 0.0;
}

// The effective snow and wetness of a hooked surface: the stronger of its static verification
// values (`kit_hooks=snow|wet`) and the live surface word (hex_render::surface_weather `uniform`, x
// snow, y wetness), except on a slot sheltered from the weather (a tunnel bore), which keeps only its
// static values. hex_render::hooks `live_surface` is the CPU twin.
struct Live {
    snow: f32,
    wetness: f32,
}

fn live(snow: f32, wetness: f32, surface: vec4<f32>, sheltered: bool) -> Live {
    if (sheltered) {
        return Live(snow, wetness);
    }
    return Live(max(snow, surface.x), max(wetness, surface.y));
}

// masks: R snow accumulation, G wetness/porosity, B night emission, A baked AO. Snow lies only on
// up-facing faces; wet surfaces darken and gloss; emitters glow by the night factor.
fn surface(input: pbr_types::PbrInput, m: vec4<f32>, snow: f32, wetness: f32, night: f32) -> pbr_types::PbrInput {
    var pbr_input = input;
    pbr_input.diffuse_occlusion *= m.a;
    let cover = m.r * snow * smoothstep(0.55, 0.85, pbr_input.N.y);
    let c0 = mix(pbr_input.material.base_color.rgb, vec3(0.90, 0.92, 0.95), cover);
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.55, cover);
    let wet = m.g * wetness * (1.0 - cover);
    pbr_input.material.base_color = vec4(c0 * mix(1.0, 0.55, wet), pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, wet);
    pbr_input.material.emissive = vec4(pbr_input.material.emissive.rgb + c0 * m.b * night * 4.0, pbr_input.material.emissive.a);
    return pbr_input;
}

// Foliage and grass seasonal tint by the instance's index (its MeshTag, or the grass group's tag):
// 0 is summer, the MVP look, and multiplies by exactly 1. The indices are hex_render::hooks
// `SEASON_*` and `GRASS_*`, picked by hex_render::season: 1 and 2 early and late autumn (orange and
// red on the oak's green: red over green about 2.5 and 4.6, owner SQ11 O2), 3 spring (mild: it also
// multiplies the blossom it shows), 4 winter on deciduous foliage, 5 winter on conifers (a slight
// cold cast: their winter look is kit_material.wesl's snow on the needles), 6 and 7 autumn and
// winter grass, 8 autumn straw on the grasses and crops (FLAG_STRAW: a straw hue of unit
// luminance, which kit_material.wesl applies after moving the texel 0.75 of the way to its
// luminance, owner SQ3 O1), 9 winter straw on the willows, applied the same way (owner WLQ5 O1).
fn season_tint(index: u32) -> vec3<f32> {
    switch index {
        case 1u: {
            return vec3(2.30, 0.50, 0.15);
        }
        case 2u: {
            return vec3(2.40, 0.28, 0.12);
        }
        case 3u: {
            return vec3(1.04, 1.10, 0.92);
        }
        case 4u: {
            return vec3(1.30, 0.52, 0.72);
        }
        case 5u: {
            return vec3(0.94, 0.94, 1.0);
        }
        case 6u: {
            return vec3(1.40, 0.88, 0.50);
        }
        case 7u: {
            return vec3(1.25, 0.70, 0.80);
        }
        case 8u: {
            return vec3(1.42, 0.96, 0.30);
        }
        case 9u: {
            return vec3(1.25, 0.98, 0.58);
        }
        default: {
            return vec3(1.0);
        }
    }
}

// A season tag's two indices (hex_render::season `SeasonTurn`): the season in force in the low four
// bits, and above them the one it turns from, read only while a season turns.
fn season_to(tag: u32) -> u32 {
    return tag & 15u;
}

fn season_from(tag: u32) -> u32 {
    return (tag >> 4u) & 15u;
}

// Seasonal blossom on a blossom slot (FLAG_BLOSSOM) by the same season index: shown in summer (0,
// the MVP look) and spring (3), hidden in autumn (1, 2) and winter (4) (owner, 2026-10-20: the
// hawthorn verge bush does not blossom in autumn and winter). hex_render::season `blossom_shown`
// is the CPU twin.
fn blossom_shown(index: u32) -> bool {
    return index == 0u || index == 3u;
}
