//! The eruption as a pure function of seconds since it started.
/// Phase starts, in seconds of the eruption.
pub const BURST: f32 = 4.0;
pub const FLOW: f32 = 6.0;
pub const COOL: f32 = 18.0;
/// The last glow is gone and the volcano is at rest again.
pub const END: f32 = 85.0;

/// The flow coordinate `s` at the crater's lip notch, where a run down a channel begins.
pub const LIP_S: f32 = 0.2;

/// What the volcano is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Rest,
    Rumble,
    Burst,
    Flow,
    Cool,
}

impl Phase {
    /// The phases of an eruption with their starts, in order.
    pub const STARTS: [(Phase, f32); 4] = [
        (Phase::Rumble, 0.0),
        (Phase::Burst, BURST),
        (Phase::Flow, FLOW),
        (Phase::Cool, COOL),
    ];

    /// The phase at `t` seconds: the last one to start, or rest outside the eruption.
    pub fn at(t: f32) -> Phase {
        if !(0.0..END).contains(&t) {
            return Phase::Rest;
        }
        Phase::STARTS
            .iter()
            .rev()
            .find(|(_, s)| t >= *s)
            .map_or(Phase::Rest, |(p, _)| *p)
    }

    pub fn name(self) -> &'static str {
        match self {
            Phase::Rest => "rest",
            Phase::Rumble => "rumble",
            Phase::Burst => "burst",
            Phase::Flow => "flow",
            Phase::Cool => "cool",
        }
    }
}

/// The weights everything drawn or shaken follows, each 0 at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weights {
    /// The crater lake's heat, 0 to 1, over its faint resting glow.
    pub crater: f32,
    /// How far down the channels the lava has run (the flow coordinate `s`): 0 when none has.
    pub front: f32,
    /// The heat of the lava in the channels, 0 to 1.
    pub heat: f32,
    /// The ash plume's strength, 0 to 1: how hard the vent throws ash out at this second.
    pub plume: f32,
    /// How hard the vent throws embers, 0 to 1.
    pub embers: f32,
    /// The camera shake's weight, 0 to 1.
    pub shake: f32,
}

impl Weights {
    pub const REST: Weights = Weights {
        crater: 0.0,
        front: 0.0,
        heat: 0.0,
        plume: 0.0,
        embers: 0.0,
        shake: 0.0,
    };
}

fn smoothstep(a: f32, b: f32, t: f32) -> f32 {
    let u = ramp(a, b, t);
    u * u * (3.0 - 2.0 * u)
}

fn ramp(a: f32, b: f32, t: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

/// The heat left at `t`: full until [`COOL`], falling fast at first and to exactly 0 at [`END`].
fn cooling(t: f32) -> f32 {
    (1.0 - ramp(COOL, END, t)).powf(1.7)
}

/// The weights `t` seconds into an eruption; exactly [`Weights::REST`] before and after it.
///
/// `reduced` (reduced motion) keeps the light and drops the movement: the whole run brightens in
/// place over the first phases and dims as usual, with no plume, embers or shake.
pub fn weights(t: f32, reduced: bool) -> Weights {
    if !(t > 0.0 && t < END) {
        return Weights::REST;
    }
    if reduced {
        let heat = smoothstep(0.0, 14.0, t) * cooling(t);
        return Weights {
            crater: heat,
            front: 1.0,
            heat,
            ..Weights::REST
        };
    }
    // The lake fills to the notch through the burst, then the lava runs, slowing as it thins.
    let run = 1.0 - (1.0 - ramp(FLOW, COOL, t)).powf(1.5);
    let front = if t < BURST {
        0.0
    } else {
        LIP_S * ramp(BURST, FLOW, t) + (1.0 - LIP_S) * run
    };
    Weights {
        crater: smoothstep(0.0, BURST + 0.5, t) * cooling(t),
        front,
        heat: smoothstep(BURST - 0.5, FLOW, t) * cooling(t),
        plume: smoothstep(BURST - 0.4, BURST + 1.0, t) * (1.0 - smoothstep(14.0, 25.0, t)),
        embers: smoothstep(BURST - 0.2, BURST + 0.2, t) * (1.0 - smoothstep(8.0, 12.0, t)),
        shake: 0.45 * smoothstep(0.0, 1.5, t) * (1.0 - smoothstep(9.0, 13.0, t))
            + 0.55 * smoothstep(BURST - 0.1, BURST, t) * (1.0 - smoothstep(BURST, 9.0, t)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: usize = 8500;

    fn times() -> impl Iterator<Item = f32> {
        (0..=STEPS).map(|i| END * i as f32 / STEPS as f32)
    }

    #[test]
    fn an_eruption_starts_from_and_returns_to_exactly_the_resting_state() {
        for reduced in [false, true] {
            for t in [f32::NEG_INFINITY, -3.0, 0.0, END, END + 0.01, 1e6, f32::NAN] {
                assert_eq!(weights(t, reduced), Weights::REST, "{t}");
            }
        }
        assert_eq!(Weights::default(), Weights::REST);
        assert_eq!(Phase::at(-0.1), Phase::Rest);
        assert_eq!(Phase::at(END), Phase::Rest);
    }

    /// No weight jumps between frames, the end included, so nothing pops.
    #[test]
    fn every_weight_stays_in_range_and_moves_smoothly() {
        for reduced in [false, true] {
            let mut prev = weights(0.0, reduced);
            for t in times().skip(1) {
                let w = weights(t, reduced);
                for (name, a, b) in [
                    ("crater", prev.crater, w.crater),
                    ("heat", prev.heat, w.heat),
                    ("plume", prev.plume, w.plume),
                    ("embers", prev.embers, w.embers),
                    ("shake", prev.shake, w.shake),
                ] {
                    assert!((0.0..=1.0).contains(&b), "{name} {b} at {t}");
                    assert!((b - a).abs() < 0.2, "{name} jumps {a} to {b} at {t}");
                }
                prev = w;
            }
        }
    }

    /// The lava leaves the lip when the flow starts, only ever runs on, and reaches the tongues'
    /// ends as the cooling starts.
    #[test]
    fn the_front_runs_from_the_lip_to_the_channel_ends() {
        assert_eq!(weights(BURST - 0.01, false).front, 0.0);
        assert!((weights(FLOW, false).front - LIP_S).abs() < 1e-5);
        assert!((weights(COOL, false).front - 1.0).abs() < 1e-5);
        let mut prev = 0.0;
        for t in times().filter(|t| *t < END) {
            let f = weights(t, false).front;
            assert!(f >= prev - 1e-6 && f <= 1.0 + 1e-5, "{f} at {t}");
            prev = f;
        }
    }

    /// The spec's phases: the crater leads, the burst throws, the flow is hottest, then all of it
    /// only cools.
    #[test]
    fn each_phase_does_its_part() {
        let rumble = weights(2.5, false);
        assert!(rumble.crater > 0.2 && rumble.shake > 0.0);
        assert_eq!((rumble.plume, rumble.embers, rumble.heat), (0.0, 0.0, 0.0));
        let burst = weights(5.0, false);
        assert!(burst.embers > 0.9 && burst.plume > 0.9 && burst.shake > rumble.shake);
        assert_eq!(weights(12.0, false).heat, 1.0);
        assert_eq!(weights(25.0, false).plume, 0.0);
        assert_eq!(weights(COOL, false).shake, 0.0);
        let mut prev = f32::MAX;
        for t in times().filter(|t| *t >= COOL) {
            let h = weights(t, false).heat;
            assert!(h <= prev);
            prev = h;
        }
        assert_eq!(
            [0.0, 4.0, 6.0, 18.0, 84.9].map(|t| Phase::at(t).name()),
            ["rumble", "burst", "flow", "cool", "cool"]
        );
    }

    #[test]
    fn reduced_motion_keeps_the_glow_and_drops_the_movement() {
        for t in times() {
            let w = weights(t, true);
            assert_eq!((w.plume, w.embers, w.shake), (0.0, 0.0, 0.0));
            assert!(
                w.front == 1.0 || w == Weights::REST,
                "the lava does not run"
            );
        }
        assert!(weights(14.0, true).heat > 0.95);
    }
}
