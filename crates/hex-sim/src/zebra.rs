//! Zebra crossings on the town streets (PRD §15 P6, `docs/kit/town-contract.md`, "Crossing"). People
//! live outside this crate, so the two sides talk once a tick: the app reports who waits and who is on
//! the road ([`Zebras::report`]), and people step out only while [`Zebra::walk`] says so.
//!
//! - **Held.** While a crossing is held, cars queue short of the bars as at a closed level crossing.
//! - **Walk.** People may step out once it is held and no car is on the bars or too near to stop.
//! - **Turns.** People step out for [`WALK_TICKS`] at most, and cars then have [`OPEN_TICKS`], so neither
//!   waits for good. Only somebody standing on the road holds the cars for longer.
//! - **Handing back.** Cars go only on a report made after the walk was withdrawn, so nobody who stepped
//!   out on the last tick is missed.

use std::collections::BTreeMap;

use hex_core::Axial;

use crate::geom::{self, Pose};
use crate::rail::CAR_LENGTH;
use crate::sim::TICK_HZ;

/// Half the bars' length along the road (m).
pub const BARS_HALF: f32 = 1.5;
/// Where a car's centre holds, back along its lane from the middle of the bars (m): its nose a metre short.
pub const CAR_ZEBRA_STOP: f32 = BARS_HALF + 1.0 + 0.5 * CAR_LENGTH;
/// Longest people keep stepping out (5 s).
pub const WALK_TICKS: u32 = 5 * TICK_HZ;
/// Least time cars have between two walks (8 s).
pub const OPEN_TICKS: u32 = 8 * TICK_HZ;
/// Longest cars are held for bars that do not clear (10 s): a player's car may stand on them.
pub const CLOSING_TICKS: u32 = 10 * TICK_HZ;

/// The people at a crossing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtZebra {
    /// Waiting at a kerb.
    pub waiting: u32,
    /// On the road.
    pub on_road: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    /// Cars go.
    Open,
    /// Cars hold, and those past the line drive clear.
    Closing,
    /// Cars hold and people may step out.
    Walk,
    /// Cars hold until the road is empty.
    Clearing,
}

/// One crossing.
#[derive(Clone, Debug, PartialEq)]
pub struct Zebra {
    /// The middle of the bars and the way the road runs.
    at: Pose,
    gate: Gate,
    /// Ticks in this state.
    since: u32,
    people: AtZebra,
}

impl Zebra {
    pub fn at(&self) -> Pose {
        self.at
    }

    /// Whether people may step out.
    pub fn walk(&self) -> bool {
        self.gate == Gate::Walk
    }

    /// Whether cars hold short of the bars.
    pub fn held(&self) -> bool {
        self.gate != Gate::Open
    }

    /// Whether a car body at `p` is on the bars or past the line before them.
    pub fn fouls(&self, p: Pose) -> bool {
        let car = [0.5 * CAR_LENGTH, 0.5 * crate::traffic::CAR_WIDTH];
        // 5 cm short of the line, where a car that stopped for it stands.
        crate::traffic::boxes_meet(p, car, self.at, [BARS_HALF + 0.95, 3.0])
    }

    fn step(&mut self, taken: bool) {
        let AtZebra { waiting, on_road } = self.people;
        let next = match self.gate {
            // Someone already on the road cannot wait for the cars' turn to end.
            Gate::Open if on_road > 0 => Gate::Closing,
            Gate::Open if waiting > 0 && self.since >= OPEN_TICKS => Gate::Closing,
            Gate::Closing if !taken => Gate::Walk,
            Gate::Closing if on_road == 0 && (waiting == 0 || self.since >= CLOSING_TICKS) => {
                Gate::Open
            }
            Gate::Walk if waiting + on_road == 0 || self.since >= WALK_TICKS => Gate::Clearing,
            Gate::Clearing if on_road == 0 => Gate::Open,
            same => same,
        };
        self.since = if next == self.gate {
            self.since.saturating_add(1)
        } else {
            0
        };
        self.gate = next;
    }
}

/// The world's zebra crossings, by cell.
#[derive(Clone, Debug, Default)]
pub struct Zebras(BTreeMap<Axial, Zebra>);

impl Zebras {
    /// Adds the crossing of a tile at `cell` whose road runs through edges 0 and 3 before `rotation`.
    pub(crate) fn insert(&mut self, cell: Axial, rotation: u8) {
        let at = Pose {
            pos: geom::cell_center(cell),
            dir: geom::rotate([1.0, 0.0], rotation),
        };
        self.0.insert(
            cell,
            Zebra {
                at,
                gate: Gate::Open,
                since: OPEN_TICKS,
                people: AtZebra::default(),
            },
        );
    }

    pub(crate) fn remove(&mut self, cell: Axial) {
        self.0.remove(&cell);
    }

    pub fn iter(&self) -> impl Iterator<Item = (Axial, &Zebra)> {
        self.0.iter().map(|(c, z)| (*c, z))
    }

    pub fn get(&self, cell: Axial) -> Option<&Zebra> {
        self.0.get(&cell)
    }

    /// Sets who is at each crossing; one `people` leaves out has nobody.
    pub fn report(&mut self, people: &BTreeMap<Axial, AtZebra>) {
        for (cell, z) in &mut self.0 {
            z.people = people.get(cell).copied().unwrap_or_default();
        }
    }

    /// Moves every crossing on a tick. `taken` says whether a car is on its bars or cannot stop for them.
    pub(crate) fn tick(&mut self, taken: impl Fn(Axial, &Zebra) -> bool) {
        for (cell, z) in &mut self.0 {
            let taken = taken(*cell, z);
            z.step(taken);
        }
    }

    /// The crossings cars hold for.
    pub fn held(&self) -> Vec<Axial> {
        self.iter().filter(|(_, z)| z.held()).map(|x| x.0).collect()
    }
}
