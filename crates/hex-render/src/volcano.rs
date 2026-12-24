//! The volcano kit piece's names and measured shape (P6,
//! `docs/superpowers/specs/2026-12-23-volcano-design.md`, "Contract between the piece and the
//! eruption"). The eruption itself is `hex_play::volcano`.
use bevy::prelude::*;

/// The kit piece, and the tile that stands on it.
pub const PIECE: &str = "volcano";
/// The lava's part name: node and mesh `volcano_lava_lod<n>` (`hex_assets::part_mesh_name`).
pub const LAVA_PART: &str = "lava";

/// The vent stands on the piece's pivot. Heights are metres above the tile's level.
pub const LIP_HEIGHT: f32 = 28.0;
pub const LIP_RADIUS: f32 = 6.5;
pub const CRATER_FLOOR: f32 = 21.0;

/// A lava part's entity. It carries no material until the runtime gives it one, and it is hidden
/// while nothing on it glows.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VolcanoLava;
