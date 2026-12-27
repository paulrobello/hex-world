//! Townspeople (PRD §15 P6, `docs/kit/town-contract.md` People): the walk and the clothes the kit shaders
//! draw from a person piece's motion data, with no skeleton (`person_motion.wesl`, in the forward and
//! prepass vertex stages, so depth, normals and every shadow cascade move with the forward pass).
//!
//! - **Asset side.** Every primitive of every LOD carries TEXCOORD_1: V is the part code ([`part_code`]),
//!   U the weight of the part's top joint. The pivots ride in the piece's bake report `person` block, which
//!   [`RIGS`] copies.
//! - **Per slot.** [`PersonRig::uniforms`] on slots with `FLAG_PERSON`.
//! - **Per instance.** The entity's `MeshTag` is the person word ([`person_word`]): the gait phase, the
//!   walk weight, the two clothing colours and the fade. Walk weight 0 is the authored pose, exactly.
//! - **Gait.** Each foot is placed on the ground and the knee solved for it: in stance (the first
//!   [`STANCE`] of its cycle) the foot moves back at the body's speed, rolling over the heel, flat, then
//!   over the ball, so it never slides; in the swing it leaves and lands at that same speed. The pelvis
//!   rises over the standing leg, and the arms swing with the other side's leg.
use bevy::math::{Vec2, Vec3, Vec4};
use std::f32::consts::{PI, TAU};

/// One person piece's joints (piece frame, +z forward, +y up) and motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonRig {
    pub hip_y: f32,
    pub knee_y: f32,
    pub ankle_y: f32,
    /// Metres the body covers in one gait cycle (two steps) at walk weight 1.
    pub cycle: f32,
    /// The shoulder pivot (y, z) and the elbow's height; the elbow hangs under the shoulder.
    pub shoulder: [f32; 2],
    pub elbow_y: f32,
    /// Arm swing amplitude (rad) at walk weight 1.
    pub swing: f32,
}

/// The person pieces' rigs: the pivots of each one's bake report `person` block
/// (`rigs_match_the_bake_reports`).
pub const RIGS: &[(&str, PersonRig)] = &[
    (
        "person_cap",
        PersonRig {
            hip_y: 0.90,
            knee_y: 0.49,
            ankle_y: 0.085,
            cycle: 1.2,
            shoulder: [1.385, -0.012],
            elbow_y: 1.10,
            swing: 0.35,
        },
    ),
    (
        "person_scarf",
        PersonRig {
            hip_y: 0.845,
            knee_y: 0.46,
            ankle_y: 0.08,
            cycle: 0.98,
            shoulder: [1.318, -0.012],
            elbow_y: 1.04,
            swing: 0.28,
        },
    ),
    (
        "person_overcoat",
        PersonRig {
            hip_y: 0.875,
            knee_y: 0.478,
            ankle_y: 0.085,
            cycle: 1.06,
            shoulder: [1.355, -0.012],
            elbow_y: 1.07,
            swing: 0.26,
        },
    ),
    (
        "person_cardigan",
        PersonRig {
            hip_y: 0.83,
            knee_y: 0.452,
            ankle_y: 0.079,
            cycle: 1.10,
            shoulder: [1.262, -0.012],
            elbow_y: 1.00,
            swing: 0.33,
        },
    ),
    (
        "person_apron",
        PersonRig {
            hip_y: 0.87,
            knee_y: 0.475,
            ankle_y: 0.085,
            cycle: 1.16,
            shoulder: [1.345, -0.012],
            elbow_y: 1.058,
            swing: 0.32,
        },
    ),
    (
        "person_dungarees",
        PersonRig {
            hip_y: 0.855,
            knee_y: 0.466,
            ankle_y: 0.083,
            cycle: 1.16,
            shoulder: [1.30, -0.012],
            elbow_y: 1.03,
            swing: 0.36,
        },
    ),
];

/// The rig of person piece `piece`.
pub fn rig(piece: &str) -> Option<&'static PersonRig> {
    RIGS.iter().find(|(id, _)| *id == piece).map(|(_, r)| r)
}

impl PersonRig {
    /// Metres one gait cycle covers at walk weight `walk`: shorter steps at a lower weight.
    pub fn stride(&self, walk: f32) -> f32 {
        self.cycle * walk.max(crate::animal::STRIDE_MIN_WALK)
    }

    /// `KitParams::animal_rig` and `KitParams::animal_head`.
    pub fn uniforms(&self) -> (Vec4, Vec4) {
        (
            Vec4::new(self.hip_y, self.knee_y, self.ankle_y, self.cycle),
            Vec4::new(self.shoulder[0], self.shoulder[1], self.elbow_y, self.swing),
        )
    }
}

/// Share of the cycle a foot is on the ground.
pub const STANCE: f32 = 0.6;
/// The foot's rolling points ahead of the ankle (m).
pub const HEEL_Z: f32 = -0.06;
pub const BALL_Z: f32 = 0.16;
/// Foot pitch (rad) as the heel lands and as the toe leaves, and where the foot goes flat and lifts.
pub const HEEL_PITCH: f32 = 0.3;
pub const TOE_PITCH: f32 = 0.6;
pub const HEEL_ROLL: f32 = 0.1;
pub const TOE_ROLL: f32 = 0.36;
/// The swinging foot's extra lift, and the pelvis's mean drop and its rise and fall (m).
pub const LIFT: f32 = 0.03;
pub const DROP: f32 = 0.028;
pub const BOB: f32 = 0.026;
/// The walking elbow's bend and how much more it bends on the forward swing (rad).
pub const ELBOW: f32 = 0.28;
pub const ELBOW_SWING: f32 = 0.18;
/// Half heights (m) of the bands the joints bend over.
pub const KNEE_BAND: f32 = 0.05;
pub const ANKLE_BAND: f32 = 0.025;
pub const ELBOW_BAND: f32 = 0.04;

/// The parts a vertex can belong to (TEXCOORD_1 V).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body = 0,
    Head = 1,
    LeftLeg = 2,
    RightLeg = 3,
    LeftArm = 4,
    RightArm = 5,
    Hem = 6,
}

/// TEXCOORD_1 V of `part`.
pub fn part_code(part: Part) -> f32 {
    (part as u8 as f32 + 0.5) / 8.0
}

/// How many colours each garment has.
pub const COLOURS: u32 = 10;

/// The person word (`MeshTag`): gait `phase` (cycles), `walk` weight, garment colours and `opacity`.
pub fn person_word(phase: f32, walk: f32, upper: u32, lower: u32, opacity: f32) -> u32 {
    let p = ((phase - phase.floor()) * 1024.0) as u32 & 0x3ff;
    let w = (walk.clamp(0.0, 1.0) * 63.0).round() as u32;
    let fade = ((1.0 - opacity.clamp(0.0, 1.0)) * 255.0).round() as u32;
    p | (w << 10) | ((upper % COLOURS) << 16) | ((lower % COLOURS) << 20) | (fade << 24)
}

/// (y, z) `d` turned by `a`: +a takes a point below the pivot forward.
fn turn(d: Vec2, a: f32) -> Vec2 {
    let (s, k) = a.sin_cos();
    Vec2::new(d.y * s + d.x * k, d.y * k - d.x * s)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn pelvis(p: f32, walk: f32) -> f32 {
    -walk * (DROP + BOB * (2.0 * TAU * (p - 0.05)).cos())
}

/// The ankle (y, z) and foot pitch at `p` through a stance.
fn planted(p: f32, z: f32, ankle_y: f32, walk: f32) -> Vec3 {
    let (pitch, pivot) = if p < HEEL_ROLL {
        (HEEL_PITCH * walk * (1.0 - p / HEEL_ROLL), HEEL_Z)
    } else if p > TOE_ROLL {
        let t = (p - TOE_ROLL) / (STANCE - TOE_ROLL);
        (-TOE_PITCH * walk * t * t, BALL_Z)
    } else {
        (0.0, 0.0)
    };
    let a = Vec2::new(0.0, z + pivot) + turn(Vec2::new(ankle_y, -pivot), pitch);
    Vec3::new(a.x, a.y, pitch)
}

/// A leg's joints and the angles of its thigh, shin and foot at leg phase `p`.
#[derive(Clone, Copy, Debug)]
struct Leg {
    hip: Vec2,
    knee: Vec2,
    ankle: Vec2,
    thigh: f32,
    shin: f32,
    foot: f32,
}

fn leg(p: f32, walk: f32, r: &PersonRig, hip_y: f32) -> Leg {
    let reach = r.cycle * walk * STANCE;
    let foot = if p < STANCE {
        planted(p, reach * (0.5 - p / STANCE), r.ankle_y, walk)
    } else {
        let from = planted(STANCE, -reach * 0.5, r.ankle_y, walk);
        let to = planted(0.0, reach * 0.5, r.ankle_y, walk);
        let q = (p - STANCE) / (1.0 - STANCE);
        let mut f = from.lerp(to, q * q * (3.0 - 2.0 * q));
        f.y += -r.cycle * walk * (1.0 - STANCE) * q * (1.0 - q) * (1.0 - 2.0 * q);
        f.x += LIFT * walk * (PI * q).sin();
        f
    };
    let hip = Vec2::new(hip_y, 0.0);
    let (l1, l2) = (r.hip_y - r.knee_y, r.knee_y - r.ankle_y);
    let mut d = foot.truncate() - hip;
    let far = (l1 + l2) * 0.9995;
    let len = d.length();
    d *= (far / len).min(1.0);
    let s = len.min(far);
    let thigh = d.y.atan2(-d.x)
        + ((l1 * l1 + s * s - l2 * l2) / (2.0 * l1 * s))
            .clamp(-1.0, 1.0)
            .acos();
    let knee = hip + turn(Vec2::new(-l1, 0.0), thigh);
    let ankle = hip + d;
    let k = ankle - knee;
    Leg {
        hip,
        knee,
        ankle,
        thigh,
        shin: k.y.atan2(-k.x),
        foot: foot.z,
    }
}

/// CPU mirror of `person_motion.wesl` `pose` for a vertex position.
pub fn pose_point(r: &PersonRig, word: u32, pos: Vec3, motion: Vec2) -> Vec3 {
    let walk = ((word >> 10) & 0x3f) as f32 / 63.0;
    if walk == 0.0 {
        return pos;
    }
    let phase = (word & 0x3ff) as f32 / 1024.0;
    let part = (motion.y.clamp(0.0, 0.999) * 8.0) as u32;
    let sink = pelvis(phase, walk);
    let yz = Vec2::new(pos.y, pos.z);
    let up = Vec2::new(sink, 0.0);
    let u = motion.x;
    let q = match part {
        2 | 3 => {
            let p = (phase + if part == 2 { 0.0 } else { 0.5 }).fract();
            let l = leg(p, walk, r, r.hip_y + sink);
            let shin = 1.0 - smoothstep(r.knee_y - KNEE_BAND, r.knee_y + KNEE_BAND, pos.y);
            let foot = 1.0 - smoothstep(r.ankle_y - ANKLE_BAND, r.ankle_y + ANKLE_BAND, pos.y);
            (yz + up) * (1.0 - u)
                + (l.hip + turn(yz - Vec2::new(r.hip_y, 0.0), l.thigh)) * u * (1.0 - shin)
                + (l.knee + turn(yz - Vec2::new(r.knee_y, 0.0), l.shin)) * u * (shin - shin * foot)
                + (l.ankle + turn(yz - Vec2::new(r.ankle_y, 0.0), l.foot)) * u * shin * foot
        }
        4 | 5 => {
            let s = (TAU * (phase + if part == 4 { 0.5 } else { 0.0 } - 0.03)).cos();
            let a = r.swing * walk * s;
            let b = a + walk * (ELBOW + ELBOW_SWING * s);
            let shoulder = Vec2::from(r.shoulder);
            let elbow = Vec2::new(r.elbow_y, r.shoulder[1]);
            let fore = 1.0 - smoothstep(r.elbow_y - ELBOW_BAND, r.elbow_y + ELBOW_BAND, pos.y);
            let joint = shoulder + turn(elbow - shoulder, a);
            (yz + up) * (1.0 - u)
                + (shoulder + turn(yz - shoulder, a) + up) * u * (1.0 - fore)
                + (joint + turn(yz - elbow, b) + up) * u * fore
        }
        6 => {
            let hip_y = r.hip_y + sink;
            let left = leg(phase, walk, r, hip_y).thigh;
            let right = leg((phase + 0.5).fract(), walk, r, hip_y).thigh;
            let side = right + (left - right) * smoothstep(-0.12, 0.12, pos.x);
            let front = smoothstep(-0.1, 0.1, pos.z);
            let a = (side.min(0.0) * (1.0 - front) + side.max(0.0) * front) * u;
            Vec2::new(hip_y, 0.0) + turn(yz - Vec2::new(r.hip_y, 0.0), a)
        }
        _ => yz + up,
    };
    Vec3::new(pos.x, q.x, q.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1.76 m adult, for the gait's own checks.
    const ADULT: PersonRig = PersonRig {
        hip_y: 0.9,
        knee_y: 0.49,
        ankle_y: 0.085,
        cycle: 1.2,
        shoulder: [1.42, -0.02],
        elbow_y: 1.12,
        swing: 0.35,
    };

    fn at(phase: f32, walk: f32, pos: Vec3, part: Part, u: f32) -> Vec3 {
        let word = person_word(phase, walk, 3, 2, 1.0);
        pose_point(&ADULT, word, pos, Vec2::new(u, part_code(part)))
    }

    #[test]
    fn rigs_match_the_bake_reports() {
        let reports = [
            (
                "person_cap",
                include_str!("../../../assets-source/kit/person_cap/bake-report.json"),
            ),
            (
                "person_scarf",
                include_str!("../../../assets-source/kit/person_scarf/bake-report.json"),
            ),
            (
                "person_overcoat",
                include_str!("../../../assets-source/kit/person_overcoat/bake-report.json"),
            ),
            (
                "person_cardigan",
                include_str!("../../../assets-source/kit/person_cardigan/bake-report.json"),
            ),
            (
                "person_apron",
                include_str!("../../../assets-source/kit/person_apron/bake-report.json"),
            ),
            (
                "person_dungarees",
                include_str!("../../../assets-source/kit/person_dungarees/bake-report.json"),
            ),
        ];
        assert_eq!(RIGS.len(), reports.len());
        for (piece, text) in reports {
            let v: serde_json::Value = serde_json::from_str(text).unwrap();
            let f = |k: &str| v["person"][k].as_f64().unwrap() as f32;
            let r = rig(piece).unwrap();
            assert_eq!(
                [
                    r.hip_y,
                    r.knee_y,
                    r.ankle_y,
                    r.elbow_y,
                    r.shoulder[0],
                    r.shoulder[1]
                ],
                [
                    "hipY",
                    "kneeY",
                    "ankleY",
                    "elbowY",
                    "shoulderY",
                    "shoulderZ"
                ]
                .map(f),
                "{piece}"
            );
        }
    }

    #[test]
    fn a_standing_person_keeps_the_authored_pose() {
        for part in [Part::Body, Part::LeftLeg, Part::RightArm, Part::Hem] {
            let p = Vec3::new(0.1, 0.4, 0.03);
            assert_eq!(at(0.37, 0.0, p, part, 1.0), p);
        }
        assert_eq!(person_word(0.0, 0.0, 0, 0, 1.0), 0);
    }

    /// While a foot is flat its heel and ball stay put on the ground as the body walks over them.
    #[test]
    fn a_flat_foot_does_not_slide() {
        for walk in [0.5, 1.0] {
            for (part, offset) in [(Part::LeftLeg, 0.0), (Part::RightLeg, 0.5)] {
                for z in [HEEL_Z, BALL_Z] {
                    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
                    for i in 0..=40 {
                        let p = HEEL_ROLL + (TOE_ROLL - HEEL_ROLL) * i as f32 / 40.0;
                        let body = p * ADULT.stride(walk);
                        let q = at(p + 1.0 - offset, walk, Vec3::new(0.0, 0.0, z), part, 1.0)
                            + Vec3::Z * body;
                        lo = lo.min(q);
                        hi = hi.max(q);
                    }
                    let d = hi - lo;
                    assert!(d.z < 0.006, "{part:?} walk {walk}: slides {} m", d.z);
                    assert!(lo.y > -0.004 && hi.y < 0.004, "{part:?}: y {lo} {hi}");
                }
            }
        }
    }

    /// No part of the sole sinks into the pavement, and the swinging foot clears it.
    #[test]
    fn the_sole_stays_above_the_ground() {
        let mut lift = 0.0f32;
        for i in 0..400 {
            let p = i as f32 / 400.0;
            for z in [-0.09, HEEL_Z, 0.0, BALL_Z, 0.18] {
                let y = at(p, 1.0, Vec3::new(0.0, 0.0, z), Part::LeftLeg, 1.0).y;
                assert!(y > -0.016, "phase {p} z {z}: {y}");
                if p > STANCE {
                    lift = lift.max(y);
                }
            }
        }
        assert!(lift > 0.05, "{lift}");
    }

    /// The knee only bends backwards, stands nearly straight, folds in the swing, and moves evenly.
    #[test]
    fn the_knee_bends_as_a_knee() {
        let bend = |p: f32| {
            let l = leg(p, 1.0, &ADULT, ADULT.hip_y + pelvis(p, 1.0));
            l.thigh - l.shin
        };
        let (mut stand, mut fold) = (f32::MAX, 0.0f32);
        for i in 0..400 {
            let p = i as f32 / 400.0;
            let b = bend(p);
            assert!(b > 0.0, "phase {p}: {b}");
            if (0.25..0.35).contains(&p) {
                stand = stand.min(b);
            }
            fold = fold.max(b);
            let step = (bend((p + 0.0025).fract()) - b).abs();
            assert!(step < 0.07, "phase {p}: the knee jumps {step} rad");
        }
        assert!(stand < 0.16, "standing knee {stand}");
        assert!((0.8..1.2).contains(&fold), "swing knee {fold}");
    }

    /// An arm swings forward with the opposite leg.
    #[test]
    fn arms_swing_against_the_legs() {
        let hand = Vec3::new(0.25, 0.85, 0.0);
        assert!(at(0.0, 1.0, hand, Part::RightArm, 1.0).z > 0.2);
        assert!(at(0.0, 1.0, hand, Part::LeftArm, 1.0).z < 0.0);
        assert!(at(0.0, 1.0, Vec3::ZERO, Part::LeftLeg, 1.0).z > 0.2);
    }

    #[test]
    fn the_shader_constants_match() {
        let src = include_str!("person_motion.wesl");
        for (name, v) in [
            ("STANCE", STANCE),
            ("HEEL_Z", HEEL_Z),
            ("BALL_Z", BALL_Z),
            ("HEEL_PITCH", HEEL_PITCH),
            ("TOE_PITCH", TOE_PITCH),
            ("HEEL_ROLL", HEEL_ROLL),
            ("TOE_ROLL", TOE_ROLL),
            ("LIFT", LIFT),
            ("DROP", DROP),
            ("BOB", BOB),
            ("ELBOW", ELBOW),
            ("ELBOW_SWING", ELBOW_SWING),
            ("KNEE_BAND", KNEE_BAND),
            ("ANKLE_BAND", ANKLE_BAND),
            ("ELBOW_BAND", ELBOW_BAND),
        ] {
            let want = format!("const {name}: f32 = {v};");
            assert!(src.contains(&want), "{want}");
        }
        assert_eq!(
            src.matches(&format!("array<vec3<f32>, {COLOURS}>")).count(),
            2
        );
        assert!(include_str!("kit_common.wesl").contains(&format!(
            "const FLAG_PERSON: u32 = {}u;",
            crate::kit_material::FLAG_PERSON
        )));
    }
}
