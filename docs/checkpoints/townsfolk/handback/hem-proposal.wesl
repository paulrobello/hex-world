// Optional change to `pose` in crates/hex-render/src/person_motion.wesl, part 6 (a hem). The front of a long
// hem hangs from the knee: below it the cloth follows the shin instead of standing out along the thigh.
// Not ready to land as it is: the LOD0 hems stay clear of the legs, but a leg comes through some coarse hems
// (up to 3 cm on LOD2, 1 cm on the apron's LOD1), so those would need more rows. The WESL below has not been compiled.
// `pose_check.py` has the same maths behind HEM_KNEE; compare docs/checkpoints/townsfolk/hem-now-and-proposed.jpg.

// The angle from the hip to leg `l` at rest height `y`: the thigh's down to the knee, then along the shin.
fn drape(l: Leg, y: f32, knee_y: f32) -> f32 {
    let q = l.knee + turn(vec2(min(y - knee_y, 0.0), 0.0), l.shin) - l.hip;
    return atan2(q.y, -q.x);
}

    } else if (part == 6u) {
        let hip_y = legs.x + sink;
        let left = leg(phase, walk, legs, hip_y);
        let right = leg(fract(phase + 0.5), walk, legs, hip_y);
        let front = smoothstep(-0.1, 0.1, position.z);
        let l = mix(left.thigh, drape(left, position.y, legs.y), front);
        let r = mix(right.thigh, drape(right, position.y, legs.y), front);
        let side = mix(r, l, smoothstep(-0.12, 0.12, position.x));
        let a = mix(min(side, 0.0), max(side, 0.0), front) * motion.x;
        // unchanged from here
