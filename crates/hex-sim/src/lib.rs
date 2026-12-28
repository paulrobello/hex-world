//! Hex World simulation core (PRD §7): stitched network graphs, routing and cars on a fixed 20 Hz
//! tick. Pure Rust with no engine dependency, so it survives a fallback off Bevy (PRD §12.1, D2).
//!
//! The app mirrors every world edit with [`Simulation::apply_place`] and
//! [`Simulation::apply_bulldoze`], then recomputes the tunnels with [`Simulation::sync_tunnels`],
//! runs [`Simulation::tick`] at [`TICK_HZ`], and draws each car at [`Car::pose_at`] and
//! [`Car::lamps_at`] (1 inside a tunnel) with the fraction of a tick elapsed since the last one.
//! Parked cars ([`Simulation::parked`]) stand still at [`ParkedCar::pose`] between trips (PRD
//! §7.1).
//!
//! A player may drive one more car among them ([`Simulation::spawn_player`],
//! [`Simulation::drive`], [`Simulation::player`]); without it the traffic runs exactly as if the
//! feature did not exist.

pub mod geom;
pub mod network;
pub mod rail;
pub mod route;
pub mod sim;
pub mod traffic;
pub mod zebra;

pub use geom::Pose;
pub use network::{Components, Link, LinkId, Network, Node, NodeId, NodeKey, TUNNEL_SEGMENT};
pub use rail::{Railway, Train, TrainId, VehicleKind, VehiclePose};
pub use route::Route;
pub use sim::player;
pub use sim::{
    CAR_FADE_TICKS, Car, CarId, CarPhase, DriveInput, Exit, HIGH_TIER_CAR_CAP, Home, JunctionAhead,
    LAMP_RAMP, Limit, MAX_LANE_OFFSET, PLAYER_CAR, ParkedCar, PlayerCar, PlayerLost, SimConfig,
    Simulation, SpawnRefusal, SpotRef, TICK_HZ, TICK_SECONDS, TurnRefusal,
};
pub use zebra::{AtZebra, Zebra, Zebras};
