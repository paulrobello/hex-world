// `hex_render::person_motion`: the townspeople's walk (crates/hex-render/src/person.rs, which mirrors it
// on the CPU and documents the contract), shared by assets/shaders/kit_vertex.wesl (forward) and
// kit_prepass.wesl (depth, normals, motion and every shadow cascade), so each pass moves a vertex with the
// same expressions. Declares no bindings and samples nothing.
//
// Inputs per vertex, in the piece frame (+z forward, +y up): position, normal, tangent direction and
// TEXCOORD_1 `motion` (U the weight of the part's top joint, V the part code (k + 0.5) / 8). Per slot:
// `legs` = (hipY, kneeY, ankleY, cycle metres) and `arms` = (shoulderY, shoulderZ, elbowY, swing rad).
// Per instance: the person word (MeshTag). Walk weight 0 returns the vertex untouched.

const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
// person.rs holds each of these (`the_shader_constants_match`).
const STANCE: f32 = 0.6;
const HEEL_Z: f32 = -0.06;
const BALL_Z: f32 = 0.16;
const HEEL_PITCH: f32 = 0.3;
const TOE_PITCH: f32 = 0.6;
const HEEL_ROLL: f32 = 0.1;
const TOE_ROLL: f32 = 0.36;
const LIFT: f32 = 0.03;
const DROP: f32 = 0.028;
const BOB: f32 = 0.026;
const ELBOW: f32 = 0.28;
const ELBOW_SWING: f32 = 0.18;
const KNEE_BAND: f32 = 0.05;
const ANKLE_BAND: f32 = 0.025;
const ELBOW_BAND: f32 = 0.04;

struct PersonPose {
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec3<f32>,
}

// A leg's joints in the (y, z) plane: the hip, the knee and the ankle, and the angles of the thigh, the shin
// and the foot (+ takes a point below its joint forward; for the foot, + lifts the toe).
struct Leg {
    hip: vec2<f32>,
    knee: vec2<f32>,
    ankle: vec2<f32>,
    thigh: f32,
    shin: f32,
    foot: f32,
}

// (y, z) `d` turned by `a`: +a takes a point below the pivot forward.
fn turn(d: vec2<f32>, a: f32) -> vec2<f32> {
    let s = sin(a);
    let k = cos(a);
    return vec2(d.y * s + d.x * k, d.y * k - d.x * s);
}

fn part_of(code: f32) -> u32 {
    return u32(clamp(code, 0.0, 0.999) * 8.0);
}

// How far the pelvis sinks at gait phase `p`: most with both feet down, least over the standing leg.
fn pelvis(p: f32, walk: f32) -> f32 {
    return -walk * (DROP + BOB * cos(2.0 * TAU * (p - 0.05)));
}

// The ankle (y, z) and foot pitch at `p` through a stance, for a foot whose sole centre is `z` ahead of the
// hip: it rolls over the heel, stands flat, then rolls over the ball.
fn planted(p: f32, z: f32, ankle_y: f32, walk: f32) -> vec3<f32> {
    var pitch = 0.0;
    var pivot = 0.0;
    if (p < HEEL_ROLL) {
        pitch = HEEL_PITCH * walk * (1.0 - p / HEEL_ROLL);
        pivot = HEEL_Z;
    } else if (p > TOE_ROLL) {
        let t = (p - TOE_ROLL) / (STANCE - TOE_ROLL);
        pitch = -TOE_PITCH * walk * t * t;
        pivot = BALL_Z;
    }
    let a = vec2(0.0, z + pivot) + turn(vec2(ankle_y, -pivot), pitch);
    return vec3(a.x, a.y, pitch);
}

fn leg(p: f32, walk: f32, legs: vec4<f32>, hip_y: f32) -> Leg {
    let reach = legs.w * walk * STANCE;
    var foot: vec3<f32>;
    if (p < STANCE) {
        foot = planted(p, reach * (0.5 - p / STANCE), legs.z, walk);
    } else {
        // The swing leaves and lands at the ground's speed, so the foot never jerks.
        let leave = planted(STANCE, -reach * 0.5, legs.z, walk);
        let land = planted(0.0, reach * 0.5, legs.z, walk);
        let q = (p - STANCE) / (1.0 - STANCE);
        let s = q * q * (3.0 - 2.0 * q);
        let v = -legs.w * walk * (1.0 - STANCE);
        foot = mix(leave, land, s);
        foot.y += v * q * (1.0 - q) * (1.0 - 2.0 * q);
        foot.x += LIFT * walk * sin(PI * q);
    }
    var out: Leg;
    out.hip = vec2(hip_y, 0.0);
    let l1 = legs.x - legs.y;
    let l2 = legs.y - legs.z;
    var d = foot.xy - out.hip;
    let far = (l1 + l2) * 0.9995;
    let len = length(d);
    d *= min(1.0, far / len);
    let r = min(len, far);
    out.thigh = atan2(d.y, -d.x) + acos(clamp((l1 * l1 + r * r - l2 * l2) / (2.0 * l1 * r), -1.0, 1.0));
    out.knee = out.hip + turn(vec2(-l1, 0.0), out.thigh);
    out.ankle = out.hip + d;
    let k = out.ankle - out.knee;
    out.shin = atan2(k.y, -k.x);
    out.foot = foot.z;
    return out;
}

fn pose(
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec3<f32>,
    motion: vec2<f32>,
    word: u32,
    legs: vec4<f32>,
    arms: vec4<f32>,
) -> PersonPose {
    var out: PersonPose;
    out.position = position;
    out.normal = normal;
    out.tangent = tangent;
    let walk = f32((word >> 10u) & 0x3fu) / 63.0;
    if (walk == 0.0) {
        return out;
    }
    let phase = f32(word & 0x3ffu) / 1024.0;
    let part = part_of(motion.y);
    let sink = pelvis(phase, walk);
    let yz = vec2(position.y, position.z);
    let n = vec2(normal.y, normal.z);
    let t = vec2(tangent.y, tangent.z);
    var q = yz + vec2(sink, 0.0);
    var qn = n;
    var qt = t;
    if (part == 2u || part == 3u) {
        let l = leg(fract(phase + select(0.5, 0.0, part == 2u)), walk, legs, legs.x + sink);
        // Weights of the thigh, the shin and the foot down the leg, from the rest height.
        let shin = 1.0 - smoothstep(legs.y - KNEE_BAND, legs.y + KNEE_BAND, position.y);
        let foot = 1.0 - smoothstep(legs.z - ANKLE_BAND, legs.z + ANKLE_BAND, position.y);
        let w = vec4(1.0 - motion.x, motion.x * (1.0 - shin), motion.x * (shin - shin * foot), motion.x * shin * foot);
        q = q * w.x
            + (l.hip + turn(yz - vec2(legs.x, 0.0), l.thigh)) * w.y
            + (l.knee + turn(yz - vec2(legs.y, 0.0), l.shin)) * w.z
            + (l.ankle + turn(yz - vec2(legs.z, 0.0), l.foot)) * w.w;
        qn = n * w.x + turn(n, l.thigh) * w.y + turn(n, l.shin) * w.z + turn(n, l.foot) * w.w;
        qt = t * w.x + turn(t, l.thigh) * w.y + turn(t, l.shin) * w.z + turn(t, l.foot) * w.w;
    } else if (part == 4u || part == 5u) {
        // Each arm swings with the other side's leg.
        let s = cos(TAU * (phase + select(0.0, 0.5, part == 4u) - 0.03));
        let a = arms.w * walk * s;
        let b = a + walk * (ELBOW + ELBOW_SWING * s);
        let shoulder = vec2(arms.x, arms.y);
        let elbow = vec2(arms.z, arms.y);
        let fore = 1.0 - smoothstep(arms.z - ELBOW_BAND, arms.z + ELBOW_BAND, position.y);
        let w = vec3(1.0 - motion.x, motion.x * (1.0 - fore), motion.x * fore);
        let up = vec2(sink, 0.0);
        let joint = shoulder + turn(elbow - shoulder, a);
        q = q * w.x + (shoulder + turn(yz - shoulder, a) + up) * w.y + (joint + turn(yz - elbow, b) + up) * w.z;
        qn = n * w.x + turn(n, a) * w.y + turn(n, b) * w.z;
        qt = t * w.x + turn(t, a) * w.y + turn(t, b) * w.z;
    } else if (part == 6u) {
        // A hem: its front goes with the leading thigh and its back with the trailing one, each side with
        // its own leg.
        let hip_y = legs.x + sink;
        let left = leg(phase, walk, legs, hip_y).thigh;
        let right = leg(fract(phase + 0.5), walk, legs, hip_y).thigh;
        let side = mix(right, left, smoothstep(-0.12, 0.12, position.x));
        let front = smoothstep(-0.1, 0.1, position.z);
        let a = mix(min(side, 0.0), max(side, 0.0), front) * motion.x;
        q = vec2(hip_y, 0.0) + turn(yz - vec2(legs.x, 0.0), a);
        qn = turn(n, a);
        qt = turn(t, a);
    }
    out.position = vec3(position.x, q.x, q.y);
    out.normal = vec3(normal.x, qn.x, qn.y);
    out.tangent = vec3(tangent.x, qt.x, qt.y);
    return out;
}

// The clothes' colours, linear : jackets and coats, then trousers and skirts.
fn upper(word: u32) -> vec3<f32> {
    var c = array<vec3<f32>, 10>(
        vec3(0.098, 0.047, 0.026),
        vec3(0.035, 0.052, 0.105),
        vec3(0.052, 0.078, 0.042),
        vec3(0.075, 0.077, 0.082),
        vec3(0.19, 0.125, 0.062),
        vec3(0.12, 0.028, 0.03),
        vec3(0.075, 0.14, 0.2),
        vec3(0.24, 0.2, 0.135),
        vec3(0.42, 0.29, 0.07),
        vec3(0.24, 0.26, 0.28),
    );
    return c[min((word >> 16u) & 15u, 9u)];
}

fn lower(word: u32) -> vec3<f32> {
    var c = array<vec3<f32>, 10>(
        vec3(0.065, 0.083, 0.036),
        vec3(0.075, 0.075, 0.078),
        vec3(0.09, 0.058, 0.036),
        vec3(0.03, 0.038, 0.062),
        vec3(0.2, 0.15, 0.09),
        vec3(0.035, 0.033, 0.034),
        vec3(0.12, 0.105, 0.085),
        vec3(0.07, 0.03, 0.026),
        vec3(0.03, 0.075, 0.17),
        vec3(0.085, 0.036, 0.02),
    );
    return c[min((word >> 20u) & 15u, 9u)];
}

// The LOD cross-fade level with the word's fade in it: a person coming or going drops pixels by the same
// dither pattern, in every pass, so they stay opaque and need no blended pipeline.
fn faded(level: i32, word: u32) -> i32 {
    if (level <= -16 || level >= 16) {
        return level;
    }
    let fade = i32(round(f32(word >> 24u) * 16.0 / 255.0));
    return select(max(level, fade), level, fade == 0);
}
